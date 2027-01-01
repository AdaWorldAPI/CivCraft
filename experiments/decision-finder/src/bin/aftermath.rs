//! `aftermath SAVE [--turns N] [--back N] [--games N] [--threads N]`: what is left of a rescue.
//!
//! [`decision_finder`] calls an order a cause when it kept a city for five turns. This plays
//! every such order on for 50 and looks at the whole nation. Fixed before the first result:
//!
//! - The order is the one that kept the city most often on the last turn that was tried and
//!   has a cause at all.
//! - All games have new dice, so that an order found by luck loses its luck here.
//! - Looked at 5, 20 and 50 turns after the loss: whether the city is ours, how many other
//!   cities we have, and how many people live in all of them.
//! - The control is the game without an order against itself with other dice.
//!
//! One line for each rescue and each time: the means of the three courses, separated by tabs.

use decision_finder::judge::{self, kept};
use decision_finder::{Options, Standing, Watch, load};
use std::path::Path;

const AFTER: [u32; 3] = [5, 20, 50];

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let save = args.next().ok_or("which saved game?")?;
    let (mut turns, mut back, mut games) = (150, 4, 96);
    let mut threads = std::thread::available_parallelism().map_or(1, usize::from);
    while let Some(name) = args.next() {
        let value = args.next().and_then(|v| v.parse::<usize>().ok());
        let value = value.ok_or_else(|| format!("{name} needs a number"))?;
        match name.as_str() {
            "--turns" => turns = value,
            "--back" => back = value.max(1),
            "--games" => games = value as u64,
            "--threads" => threads = value.max(1),
            _ => return Err(format!("unknown option {name}")),
        }
    }
    let seat = 1;
    let (game, id) = load(Path::new(&save), seat, None)?;
    let options = Options {
        turns: turns as u32,
        back,
        threads,
        seed: 1,
        null: false,
    };
    let mut watch = Watch::new(game, (seat, id), options)?;
    let mut pool = judge::lanes();
    let name = Path::new(&save).file_stem().unwrap_or_default();
    let name = name.to_string_lossy();
    let mut losses = 0;
    for _ in 0..turns {
        for case in watch.turn() {
            losses += 1;
            let loss = case.clone().settle(&mut pool);
            let helped = loss.tried.iter().rev();
            let mut helped = helped.filter(|t| t.verdict.causes().next().is_some());
            let Some(tried) = helped.next() else {
                continue;
            };
            let rate = |w: &u8| {
                let games = tried.trials[usize::from(*w)].concat();
                kept(&games) * 1000 / games.len()
            };
            let best = tried.verdict.causes().max_by_key(rate).expect("a cause");
            let order = tried.orders[usize::from(best) - 1];
            let play =
                |order, first| case.aftermath((tried.turn, order), &AFTER, first..first + games);
            let courses = [play(None, 0), play(Some(order), 0), play(None, games)];
            for (i, after) in AFTER.iter().enumerate() {
                let mean = |of: &dyn Fn(&Standing) -> f64, course: &Vec<Vec<Standing>>| {
                    course.iter().map(|g| of(&g[i])).sum::<f64>() / course.len() as f64
                };
                let all = |of: &dyn Fn(&Standing) -> f64| {
                    let means = courses.iter().map(|c| format!("{:.3}", mean(of, c)));
                    means.collect::<Vec<_>>().join("\t")
                };
                println!(
                    "{name}\t{}\t{}\t{}\t{}\t{}\t{after}\t{}\t{}\t{}",
                    loss.city.get(),
                    loss.turn,
                    loss.turn - tried.turn,
                    order.name().replace(' ', "_"),
                    match loss.taken {
                        None => "gone",
                        Some((_, true)) => "war",
                        Some((_, false)) => "peace",
                    },
                    all(&|s| f64::from(u8::from(s.city))),
                    all(&|s| s.others as f64),
                    all(&|s| f64::from(s.people)),
                );
            }
        }
    }
    eprintln!("{name}: {losses} cities lost");
    Ok(())
}
