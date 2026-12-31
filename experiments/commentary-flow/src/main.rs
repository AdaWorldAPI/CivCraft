//! `commentary-flow SAVE [--voice companion|coach] [--live MODEL] [--seat N] [--as PLAYER]
//! [--turns N] [--back N] [--seed N] [--threads N]`
//!
//! Plays a save on, takes the lost city that has most to tell, and talks about it in the
//! terminal. An empty line ends the conversation.

use commentary::Voice;
use commentary_flow::facts::moment;
use commentary_flow::flow::{Conversations, Sessions};
use commentary_flow::model::{live, silent};
use commentary_flow::talk::{Pointer, Talks, Who};
use decision_finder::{Loss, Options, find, load};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

fn number<T: std::str::FromStr>(name: &str, value: Option<String>) -> Result<T, String> {
    let value = value.ok_or_else(|| format!("{name} needs a value"))?;
    value
        .parse()
        .map_err(|_| format!("{name} cannot be {value}"))
}

/// A loss an order would have helped with comes first, then the earliest.
fn told(losses: &[Loss]) -> Option<&Loss> {
    let helped = |l: &&Loss| l.tried.iter().any(|t| t.verdict.causes().next().is_some());
    losses.iter().find(helped).or(losses.first())
}

fn show(talks: &Talks, at: Pointer) {
    let line = talks.get(at).and_then(|t| t.lines.last().cloned());
    if let Some(line) = line.filter(|l| l.who == Who::Voice) {
        println!("\n{}", line.text);
        if let Some(why) = line.plain_because {
            println!("[not the voice's own answer: {why}]");
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut save, mut seat, mut player) = (None, 1, None);
    let (mut voice, mut model) = (Voice::Companion, None);
    let mut options = Options {
        turns: 60,
        back: 8,
        threads: std::thread::available_parallelism().map_or(1, usize::from),
        seed: 1,
        null: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--voice" => {
                voice = match args.next().as_deref() {
                    Some("companion") => Voice::Companion,
                    Some("coach") => Voice::Coach,
                    _ => return Err("--voice is companion or coach".into()),
                }
            }
            "--live" => model = Some(args.next().ok_or("--live needs a model")?),
            "--seat" => seat = number(&arg, args.next())?,
            "--as" => player = Some(args.next().ok_or("--as needs a player")?),
            "--turns" => options.turns = number(&arg, args.next())?,
            "--back" => options.back = number::<usize>(&arg, args.next())?.max(1),
            "--threads" => options.threads = number::<usize>(&arg, args.next())?.max(1),
            "--seed" => options.seed = number(&arg, args.next())?,
            _ if arg.starts_with("--") => return Err(format!("unknown option {arg}")),
            _ => save = Some(PathBuf::from(arg)),
        }
    }
    let save = save.ok_or("which saved game?")?;
    let (voices, used) = match &model {
        Some(model) => live(model).map(|(voices, used)| (voices, Some(used)))?,
        None => (silent(), None),
    };
    let (game, id) = load(&save, seat, player.as_deref())?;
    let mut world: Vec<String> = game.cities().iter().map(|c| c.name.clone()).collect();
    println!("Playing on for {} turns.", options.turns);
    let losses = find(game, (seat, id), &options, |loss| {
        println!("{} was lost on turn {}.", loss.name, loss.turn);
    });
    let Some(loss) = told(&losses) else {
        println!("No city was lost: nothing to talk about.");
        return Ok(());
    };
    world.extend(losses.iter().map(|l| l.name.clone()));
    let moment = moment(loss);
    println!("\nWhat the voice knows:");
    for fact in &moment.facts {
        println!("  {fact}");
    }

    let talks = Arc::new(Talks::default());
    let at = talks.open(&moment, voice, &world);
    let talk = Conversations::new(talks.clone(), Arc::new(Sessions::default()), voices);
    let mut waits = talk
        .begin("terminal", at)
        .await
        .map_err(|e| e.to_string())?;
    show(&talks, at);
    let mut input = std::io::stdin().lock().lines();
    while waits {
        print!("\n> ");
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        let Some(Ok(said)) = input
            .next()
            .filter(|l| l.as_ref().is_ok_and(|l| !l.trim().is_empty()))
        else {
            break;
        };
        waits = talk
            .answer("terminal", &said)
            .await
            .map_err(|e| e.to_string())?;
        show(&talks, at);
    }
    if let Some(used) = used {
        let (input, output) = (
            used.0.load(Ordering::Relaxed),
            used.1.load(Ordering::Relaxed),
        );
        println!("\n[{input} tokens in, {output} out]");
    }
    Ok(())
}
