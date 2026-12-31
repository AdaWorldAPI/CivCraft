//! What a finding of `decision-finder` lets a voice say, in plain sentences.

use commentary::{Kind, Moment};
use decision_finder::judge::kept;
use decision_finder::lane::Order;
use decision_finder::{AFTER, Loss, Tried};

fn bought(order: Order) -> &'static str {
    match order {
        Order::Send => "with one more defender sent there",
        Order::Hire => "with one more defender bought there",
        Order::Both => "with one more defender sent and one bought",
    }
}

/// The last trial of a lane, which is the larger one if there were two.
fn held(tried: &Tried, lane: usize) -> (usize, usize) {
    let games = tried.trials[lane].last().map_or(&[][..], Vec::as_slice);
    (kept(games), games.len())
}

/// The moment a loss is told as. Every number is a count of played-out games.
#[must_use]
pub fn moment(loss: &Loss) -> Moment {
    let (city, lost) = (&loss.name, loss.turn);
    let how = match loss.taken {
        Some((_, true)) => "an enemy took it in a war",
        Some((_, false)) => "it went over to another nation in peace",
        None => "it was destroyed",
    };
    let mut facts = vec![
        format!("The player lost the city {city} on turn {lost}: {how}."),
        format!(
            "The turns before it were played out again with other dice, against the rules of \
             the computer nations. The city held if it still stood {AFTER} turns later."
        ),
    ];
    let mut plain = format!("{city} was lost on turn {lost}: {how}.");
    let mut kind = Kind::Setback;

    let helped = |t: &&Tried| t.verdict.causes().next().is_some();
    if let Some(tried) = loss.tried.iter().find(helped) {
        // The best certified lane, also when it still loses the city more often than not.
        let best = tried.verdict.causes().map(usize::from);
        let best = best
            .max_by_key(|&w| held(tried, w).0)
            .expect("a certified lane");
        let ((with, games), (without, _)) = (held(tried, best), held(tried, 0));
        let (turn, order) = (tried.turn, bought(tried.orders[best - 1]));
        facts.push(format!(
            "From turn {turn} on, the city held in {without} of {games} games as the player \
             went on, and in {with} of {games} {order} on turn {turn}."
        ));
        if with < games {
            facts.push(format!(
                "Even so it fell in the other {} games.",
                games - with
            ));
        }
        let soldiers = if tried.in_sight == 1 {
            "soldier"
        } else {
            "soldiers"
        };
        facts.push(format!(
            "On turn {turn} the player could see {} foreign {soldiers} near {city}.",
            tried.in_sight
        ));
        if turn < lost {
            facts.push(format!(
                "After turn {turn} it was too late for every order that was tried."
            ));
        }
        plain = format!(
            "{plain} One more defender on turn {turn} would have kept it in {with} of {games} games."
        );
        kind = Kind::MissedChance;
    } else {
        facts.push("No order that was tried clearly kept the city.".into());
    }
    let safe = |t: &&Tried| t.kept_anyway() > 0.5;
    if let Some(tried) = loss.tried.last().filter(safe) {
        let (kept, games) = held(tried, 0);
        facts.push(format!(
            "On turn {} the city was still safe more often than not: it held in {kept} of \
             {games} games without any other order.",
            tried.turn
        ));
        if tried.turn == lost {
            facts.push(format!(
                "That was the very turn it fell, so losing {city} was bad luck."
            ));
            plain = format!(
                "{plain} It was bad luck: with other dice it held in {kept} of {games} games."
            );
        }
    }
    Moment {
        kind,
        facts,
        names: city.split_whitespace().map(str::to_owned).collect(),
        certified: None,
        plain,
    }
}
