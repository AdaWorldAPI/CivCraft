//! `civcraft-table`: a game for several people in their browsers.
//!
//! | variable | |
//! | --- | --- |
//! | `PORT` | where the table is, 8080 without it |
//! | `TABLE_PATIENCE` | seconds the others have once the first is ready, 180 without it |
//! | `TABLE_SAVE` | a file to go on from after a restart. Without it the game is not kept |
//! | `TABLE_ADDRESS` | the address in front of the link that is printed |

use civcraft_table::{serve, table::Table};
use std::net::TcpListener;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    let patience = Duration::from_secs(number("TABLE_PATIENCE", 180)?);
    let save = std::env::var_os("TABLE_SAVE").filter(|v| !v.is_empty());
    let listener =
        TcpListener::bind(("::", port)).or_else(|_| TcpListener::bind(("0.0.0.0", port)));
    let listener = listener.map_err(|e| format!("port {port}: {e}"))?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let seed = now.map_or(0, |d| d.as_nanos() as u64);
    let table = Table::open(seed, patience, save.map(Into::into))?;
    let address = number("TABLE_ADDRESS", format!("http://localhost:{port}"))?;
    // Whoever reads this has the first seat and with it the invitations.
    println!(
        "The first seat: {address}/#{}",
        serve::hex(&table.seats[0].key)
    );
    serve::serve(listener, table)
}
