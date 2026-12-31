//! The headless runner with the players of this crate.

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    civcraft_headless::run_headless_cli(&args, border_recipes::registry())
}
