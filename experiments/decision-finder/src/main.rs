//! `decision-finder SAVE [--seat N] [--as PLAYER] [--turns N] [--back N] [--seed N]
//! [--threads N] [--null]`

use decision_finder::judge::{by_chance, certification, changed, kept};
use decision_finder::{AFTER, Loss, Options, Tried, find, load};
use std::path::PathBuf;

fn number<T: std::str::FromStr>(name: &str, value: Option<String>) -> Result<T, String> {
    let value = value.ok_or_else(|| format!("{name} needs a value"))?;
    value
        .parse()
        .map_err(|_| format!("{name} cannot be {value}"))
}

fn show(loss: &Loss) {
    let how = match loss.taken {
        None => "it is gone".to_owned(),
        Some((to, true)) => format!("seat {to} took it, at war"),
        Some((to, false)) => format!("it went to seat {to}, at peace"),
    };
    println!(
        "\n{} (city {}) was lost on turn {}: {how}.",
        loss.name,
        loss.city.get(),
        loss.turn
    );
    for tried in &loss.tried {
        let rate = |trials: &[Vec<bool>]| {
            let each = trials.iter().map(|t| format!("{} of {}", kept(t), t.len()));
            each.collect::<Vec<_>>().join(", then ")
        };
        println!(
            "  turn {}, {} foreign soldiers in sight. As played: kept in {}.",
            tried.turn,
            tried.in_sight,
            rate(&tried.trials[0])
        );
        for (i, order) in tried.orders.iter().enumerate() {
            let lane = &tried.trials[i + 1];
            let pairs = tried.trials[0].iter().zip(lane).map(|(a, b)| {
                let (better, worse) = changed(a, b);
                format!("+{better} -{worse} p={:.4}", by_chance((better, worse)))
            });
            println!(
                "    W{} {}: kept in {} ({}) {:?}",
                i + 1,
                order.name(),
                rate(lane),
                pairs.collect::<Vec<_>>().join(", then "),
                certification(tried.verdict.edges[i + 1]),
            );
        }
    }
    let name = |tried: &Tried, w: u8| tried.orders[usize::from(w) - 1].name();
    let helped = |t: &&Tried| t.verdict.causes().next().is_some();
    match loss.tried.iter().find(helped) {
        None => println!("  No order tried clearly kept the city."),
        Some(tried) => {
            let orders: Vec<_> = tried.verdict.causes().map(|w| name(tried, w)).collect();
            println!(
                "  Last turn on which an order helped: {} ({}).",
                tried.turn,
                orders.join("; ")
            );
        }
    }
    let Some(last) = loss.tried.last() else {
        return;
    };
    if let Some(w) = last.verdict.lane {
        println!(
            "  On turn {} it saved the city more often than not: {}.",
            last.turn,
            name(last, w)
        );
    } else if last.settles() {
        println!(
            "  On turn {} the loss was not on its way yet: the city was safe more often than not.",
            last.turn
        );
    }
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut save, mut seat, mut player) = (None, 1, None);
    let mut options = Options {
        turns: 60,
        back: 8,
        threads: std::thread::available_parallelism().map_or(1, usize::from),
        seed: 1,
        null: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seat" => seat = number(&arg, args.next())?,
            "--as" => player = Some(args.next().ok_or("--as needs a player")?),
            "--turns" => options.turns = number(&arg, args.next())?,
            "--back" => options.back = number::<usize>(&arg, args.next())?.max(1),
            "--threads" => options.threads = number::<usize>(&arg, args.next())?.max(1),
            "--seed" => options.seed = number(&arg, args.next())?,
            "--null" => options.null = true,
            _ if arg.starts_with("--") => return Err(format!("unknown option {arg}")),
            _ => save = Some(PathBuf::from(arg)),
        }
    }
    let save = save.ok_or("which saved game?")?;
    let (game, id) = load(&save, seat, player.as_deref())?;
    println!(
        "Seat {seat}, {}, {} turns from turn {}. Kept means: still ours {AFTER} turns after the loss.",
        game.seat_agent_name(seat).unwrap_or("?"),
        options.turns,
        game.turn()
    );
    let losses = find(game, (seat, id), &options, show);
    let tried = losses.iter().flat_map(|l| &l.tried);
    let lanes: usize = tried.clone().map(|t| t.orders.len()).sum();
    let causes: usize = tried.map(|t| t.verdict.causes().count()).sum();
    println!(
        "\n{} cities lost, {lanes} lanes tried, {causes} certified as causes.",
        losses.len()
    );
    Ok(())
}
