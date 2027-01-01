//! The table on the web. Three things are asked for: the page, how things stand, and a move.
//!
//! The key of a seat stands behind the `#` of the link, which a browser does not send, and then
//! in the header `x-seat`. So it is in no address and in no log of a server in between.

use crate::art;
use crate::book;
use crate::table::{Key, Table};
use crate::wire::{self, LONGEST_ACT};
use std::io::Read as _;
use std::net::TcpListener;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

const PAGE: &str = include_str!("page.html");
const LAND: &str = include_str!("land.js");
const BOOK: &str = include_str!("book.js");
/// Requests that are answered at the same time.
const HANDS: usize = 4;
const TICK: Duration = Duration::from_millis(250);

type Shared = Arc<Mutex<Table>>;
type Answer = Response<std::io::Cursor<Vec<u8>>>;

fn table(shared: &Shared) -> MutexGuard<'_, Table> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn answer(status: u16, kind: &str, body: impl Into<Vec<u8>>) -> Answer {
    keep(status, kind, "no-store", body)
}

fn keep(status: u16, kind: &str, how_long: &str, body: impl Into<Vec<u8>>) -> Answer {
    let headers = [
        ("content-type", kind),
        ("cache-control", how_long),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; script-src 'self' 'unsafe-inline'; img-src 'self'; style-src 'unsafe-inline'; \
             connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    ];
    let mut response = Response::from_data(body).with_status_code(status);
    for (name, value) in headers {
        response.add_header(Header::from_bytes(name, value).expect("a header in plain letters"));
    }
    response
}

fn say(status: u16, text: &str) -> Answer {
    answer(status, "text/plain; charset=utf-8", text)
}

#[must_use]
pub fn hex(key: &Key) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Key> {
    if text.len() != 32 || !text.is_ascii() {
        return None;
    }
    let mut key = Key::default();
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(key)
}

fn reply(shared: &Shared, request: &mut Request) -> Answer {
    let url = request.url().to_owned();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    if let (Method::Get, Some(sheet)) = (request.method(), art::sheet(path)) {
        let for_good = "public, max-age=31536000, immutable";
        return keep(200, "image/webp", for_good, sheet);
    }
    match (request.method(), path) {
        (Method::Get, "/") => return answer(200, "text/html; charset=utf-8", PAGE),
        (Method::Get, "/land.js") => return answer(200, "text/javascript; charset=utf-8", LAND),
        (Method::Get, "/book.js") => return answer(200, "text/javascript; charset=utf-8", BOOK),
        (Method::Get, "/names") => return say(200, &wire::names()),
        (Method::Get, "/book") => return say(200, book::book()),
        (Method::Get, "/health") => {
            drop(table(shared));
            return say(200, "ok\n");
        }
        (Method::Get, "/state") | (Method::Post, "/act") => {}
        _ => return say(404, "nothing here\n"),
    }
    let key = request.headers().iter().find(|h| h.field.equiv("x-seat"));
    let Some(key) = key.and_then(|h| unhex(h.value.as_str())) else {
        return say(403, "This link belongs to no seat.");
    };
    let mut body = Vec::new();
    if *request.method() == Method::Post {
        // One byte more, so that what is too long is not cut and taken for something else.
        let most = LONGEST_ACT as u64 + 1;
        if request
            .as_reader()
            .take(most)
            .read_to_end(&mut body)
            .is_err()
        {
            return say(400, "That did not arrive.");
        }
    }
    let now = Instant::now();
    let mut table = table(shared);
    let Some(seat) = table.seat_of(&key, now) else {
        return say(403, "This link belongs to no seat.");
    };
    if path == "/state" {
        if query.strip_prefix("since=").and_then(|v| v.parse().ok()) == Some(table.version) {
            return answer(204, "application/octet-stream", Vec::new());
        }
        let state = wire::state(&mut table, seat, now);
        return answer(200, "application/octet-stream", state);
    }
    let Some(act) = wire::read_act(&body) else {
        return say(400, "That is no move.");
    };
    match table.act(seat, act) {
        Ok(()) => say(200, ""),
        Err(why) => say(409, &why),
    }
}

/// Serves the table for good. The game runs on this thread, so that one that breaks ends the
/// program and is started again with what was saved.
///
/// # Errors
/// The listener cannot be used.
pub fn serve(listener: TcpListener, open: Table) -> Result<(), String> {
    let server = Server::from_listener(listener, None).map_err(|e| e.to_string())?;
    let server = Arc::new(server);
    let shared: Shared = Arc::new(Mutex::new(open));
    for _ in 0..HANDS {
        let (server, shared) = (server.clone(), shared.clone());
        std::thread::spawn(move || {
            loop {
                // Who hangs up gets no answer; the next one does.
                if let Ok(mut request) = server.recv() {
                    let response = reply(&shared, &mut request);
                    let _ = request.respond(response);
                }
            }
        });
    }
    loop {
        table(&shared).tick(Instant::now());
        std::thread::sleep(TICK);
    }
}
