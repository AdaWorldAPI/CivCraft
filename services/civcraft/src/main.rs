//! `civcraft-service`: a game that plays itself. One nation is played by `sonata-recipes`, the
//! player that reasons with lance-graph, in this process. When it loses a city, the finder
//! plays the turns before it out again, here as well,
//! while the game goes on.
//!
//! | variable | |
//! | --- | --- |
//! | `PORT` | where `/` and `/health` are answered, 8080 without it |
//! | `CIVCRAFT_PACE` | seconds a turn takes at least, 20 without it |
//! | `CIVCRAFT_THREADS` | games the finder plays at once, 2 without it |
//! | `CIVCRAFT_SAVE` | a file to go on from after a restart. Without it a new game begins |

mod game;

use game::Game;
use std::sync::Arc;
use std::time::Duration;
use world_host::Host;

/// A turn takes far less than a second.
const LONGEST_TURN: Duration = Duration::from_secs(5 * 60);

fn number<T: std::str::FromStr>(name: &str, default: T) -> Result<T, String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => value
            .parse()
            .map_err(|_| format!("{name} cannot be {value}")),
        _ => Ok(default),
    }
}

fn main() -> Result<(), String> {
    let port = number("PORT", 8080u16)?;
    let pace = Duration::from_secs(number("CIVCRAFT_PACE", 20)?);
    let threads = number("CIVCRAFT_THREADS", 2usize)?.max(1);
    let save = std::env::var_os("CIVCRAFT_SAVE").filter(|v| !v.is_empty());
    let listener = world_host::listen(port).map_err(|e| format!("port {port}: {e}"))?;
    let host = Arc::new(Host::new(LONGEST_TURN.max(pace * 2)));
    let serving = host.clone();
    std::thread::spawn(move || serving.serve(&listener));
    let mut game = Game::begin(threads, save.map(Into::into))?;
    // On this thread, so that a game that breaks ends the program and is started again.
    host.run(&mut game, pace)
}
