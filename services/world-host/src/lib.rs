//! Runs a world that goes on by itself: a game with a player that reasons in the same process.
//! The host keeps the pace, remembers what happened and answers whether it is alive. It knows
//! no game; [`World`] is all it asks of one.
//!
//! `GET /health` is 200 while the world goes on and 503 once it has stood still for too long.
//! `GET /` is a page of plain text. Nothing can be changed from outside.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Moments that are kept.
const KEPT: usize = 100;
/// A request that takes longer than this is given up.
const PATIENCE: Duration = Duration::from_secs(5);
const LONGEST: usize = 4096;

/// Something that happened to the player. One moment may be told twice: at once, and again
/// under the same number when it is known why it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    pub number: u32,
    pub turn: u32,
    pub text: String,
}

/// A game that goes on by itself.
pub trait World {
    /// Goes one step on: a turn, a day, whatever it counts in. When it is over, it starts anew.
    fn step(&mut self, tells: &mut dyn FnMut(Moment));

    /// How things stand, in a few lines of plain text.
    fn stands(&self) -> String;
}

/// Listens on every address of this machine. A private network such as Railway's is IPv6, and
/// that takes IPv4 as well; where there is no IPv6, IPv4 has to do.
///
/// # Errors
/// The port is taken, or may not be used.
pub fn listen(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind(("::", port)).or_else(|_| TcpListener::bind(("0.0.0.0", port)))
}

struct State {
    moved: Instant,
    stands: String,
    moments: VecDeque<Moment>,
}

pub struct Host {
    state: Mutex<State>,
    /// A world that has not gone on for this long is taken to be dead.
    longest_step: Duration,
}

impl Host {
    #[must_use]
    pub fn new(longest_step: Duration) -> Self {
        Self {
            state: Mutex::new(State {
                moved: Instant::now(),
                stands: "The world is being made.\n".into(),
                moments: VecDeque::new(),
            }),
            longest_step,
        }
    }

    /// Every change is a single assignment, so what a thread left behind when it died is whole.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn hears(&self, moment: Moment) {
        println!(
            "turn {}, moment {}: {}",
            moment.turn, moment.number, moment.text
        );
        let mut state = self.state();
        state.moments.retain(|m| m.number != moment.number);
        state.moments.push_back(moment);
        if state.moments.len() > KEPT {
            state.moments.pop_front();
        }
    }

    /// One step of `world`.
    pub fn step(&self, world: &mut dyn World) {
        world.step(&mut |moment| self.hears(moment));
        let stands = world.stands();
        let mut state = self.state();
        state.stands = stands;
        state.moved = Instant::now();
    }

    /// Lets `world` go on for good, a step every `pace` at most.
    pub fn run(&self, world: &mut dyn World, pace: Duration) -> ! {
        loop {
            let began = Instant::now();
            self.step(world);
            std::thread::sleep(pace.saturating_sub(began.elapsed()));
        }
    }

    #[must_use]
    pub fn alive(&self) -> bool {
        self.state().moved.elapsed() <= self.longest_step
    }

    fn page(&self) -> String {
        let state = self.state();
        let mut page = state.stands.clone();
        for m in state.moments.iter().rev() {
            page.push_str(&format!("\n[{}] turn {}: {}", m.number, m.turn, m.text));
        }
        page.push('\n');
        page
    }

    fn answer(&self, request: &[u8]) -> (&'static str, String) {
        let line = request.split(|b| *b == b'\r').next().unwrap_or_default();
        match line {
            [b'G', b'E', b'T', b' ', rest @ ..] => match rest.split(|b| *b == b' ').next() {
                Some(b"/health") if self.alive() => ("200 OK", "ok\n".into()),
                Some(b"/health") => ("503 Service Unavailable", "it stands still\n".into()),
                Some(b"/") => ("200 OK", self.page()),
                _ => ("404 Not Found", "nothing here\n".into()),
            },
            _ => ("405 Method Not Allowed", "only GET\n".into()),
        }
    }

    fn talk(&self, mut stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        let mut request = Vec::new();
        let mut part = [0; 512];
        while !request.windows(4).any(|w| w == b"\r\n\r\n") {
            let read = stream.read(&mut part)?;
            if read == 0 || request.len() + read > LONGEST {
                return Ok(());
            }
            request.extend_from_slice(&part[..read]);
        }
        let (status, body) = self.answer(&request);
        write!(
            stream,
            "HTTP/1.1 {status}\r\ncontent-type: text/plain; charset=utf-8\r\n\
             content-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    /// Answers one request after the other, for good.
    pub fn serve(&self, listener: &TcpListener) -> ! {
        loop {
            // Whoever hangs up or is too slow gets no answer; the next one does.
            if let Ok((stream, _)) = listener.accept() {
                let _ = self.talk(stream);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    struct Clock(u32);

    impl World for Clock {
        fn step(&mut self, tells: &mut dyn FnMut(Moment)) {
            self.0 += 1;
            let mut tell = |text: &str| {
                tells(Moment {
                    number: self.0,
                    turn: self.0,
                    text: text.into(),
                });
            };
            tell("it struck");
            if self.0 == 2 {
                tell("it struck because it was wound up");
            }
        }

        fn stands(&self) -> String {
            format!("{} o'clock\n", self.0)
        }
    }

    fn get(at: std::net::SocketAddr, request: &str) -> String {
        let mut stream = TcpStream::connect(at).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    fn served(longest_step: Duration) -> (Arc<Host>, std::net::SocketAddr) {
        let listener = listen(0).unwrap();
        let at = ([127, 0, 0, 1], listener.local_addr().unwrap().port()).into();
        let host = Arc::new(Host::new(longest_step));
        let serving = host.clone();
        std::thread::spawn(move || serving.serve(&listener));
        (host, at)
    }

    #[test]
    fn a_moment_told_again_replaces_the_first() {
        let (host, at) = served(Duration::from_secs(60));
        let mut clock = Clock(0);
        host.step(&mut clock);
        host.step(&mut clock);
        let page = get(at, "GET / HTTP/1.1\r\n\r\n");
        assert!(page.starts_with("HTTP/1.1 200 OK\r\n"), "{page}");
        assert!(
            page.contains("2 o'clock\n\n[2] turn 2: it struck because"),
            "{page}"
        );
        assert_eq!(page.matches("[2]").count(), 1);
        assert_eq!(page.matches("[1]").count(), 1);
    }

    #[test]
    fn a_world_that_stands_still_is_not_healthy() {
        let health = "GET /health HTTP/1.1\r\n\r\n";
        let (host, at) = served(Duration::from_millis(300));
        host.step(&mut Clock(0));
        assert!(get(at, health).starts_with("HTTP/1.1 200"));
        std::thread::sleep(Duration::from_millis(400));
        assert!(get(at, health).starts_with("HTTP/1.1 503"));
        host.step(&mut Clock(0));
        assert!(get(at, health).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn nothing_else_is_answered() {
        let (_, at) = served(Duration::from_secs(60));
        assert!(get(at, "GET /save HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 404"));
        assert!(get(at, "POST / HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 405"));
        // Too long to be a request of ours, and one that hangs up early.
        assert_eq!(get(at, &"x".repeat(LONGEST - 1)[..]).len(), 0);
    }
}
