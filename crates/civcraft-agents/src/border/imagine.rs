//! The one imagined comparison of the border choice: if the units in sight
//! attacked at once, would the city hold as it is, and with one more
//! defender? The attack is our assumption, made with explicit commands. The
//! answer compares plans and is never evidence of what the rival intends.

use super::evidence::{Episode, Sight};
use crate::sonata::seam;
use civcraft_sim::agent_api::{Assumptions, Command, ImaginedGame, SeatView, UnitId};

/// The most imagined turns in one game, and in all of them together. That
/// leaves Sonata's own siege comparison 2 of the seat's 10.
const TURNS: u32 = 3;
const ALL_TURNS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Imagined {
    pub follow_holds: bool,
    pub guard_holds: bool,
    pub turns: u32,
    pub games: u32,
}

/// `None` when imagining is off, its budget is spent, or the attack cannot be
/// staged. One roll of the dice proves little: when the budget allows, each
/// option is played twice, and a city holds only if it held every time.
pub(super) fn attack_now(
    view: &SeatView<'_>,
    e: &Episode,
    reserve: Option<UnitId>,
) -> Option<Imagined> {
    let now = view.turn();
    // They walk on this turn too, so they strike one advance earlier.
    let turns = (e.arrival(view, now)? - now)
        .saturating_sub(1)
        .clamp(1, TURNS);
    let samples = if 4 * turns <= ALL_TURNS { 2 } else { 1 };
    let mut result = Imagined {
        follow_holds: true,
        guard_holds: true,
        turns: 0,
        games: 0,
    };
    for sample in 0..samples {
        let assumptions = Assumptions {
            seed: u64::from(now) << 24 ^ u64::from(e.id) << 8 ^ sample,
            ..Assumptions::default()
        };
        let start = view.imagine(&assumptions)?;
        let mut guarded = start.copy()?;
        if let Some(unit) = reserve {
            guarded.apply(Command::GoTo(unit, e.home.0, e.home.1));
        }
        let (follow, first) = play(start, e, turns)?;
        let (guard, second) = play(guarded, e, turns)?;
        result.follow_holds &= follow;
        result.guard_holds &= guard;
        result.turns += first + second;
        result.games += 2;
    }
    Some(result)
}

/// Plays the attack out; whether we still hold the city, and the turns used.
fn play(mut game: ImaginedGame, e: &Episode, turns: u32) -> Option<(bool, u32)> {
    let rival = usize::from(e.rival);
    let seat = game.view().seat();
    if !game.apply_as(rival, Command::CancelPact(seat)) {
        return None;
    }
    let mut spent = 0;
    loop {
        for t in e.units.iter().filter(|t| t.sight == Sight::InSight) {
            advance(&mut game, t.unit, e);
        }
        let held = game.view().cities().iter().any(|c| c.id == e.city);
        if !held || spent == turns {
            return Some((held, spent));
        }
        if !game.advance_turn() {
            return None;
        }
        spent += 1;
    }
}

/// One attacker walks at the city, and attacks once beside it.
fn advance(game: &mut ImaginedGame, unit: UnitId, e: &Episode) {
    let rival = usize::from(e.rival);
    let at = |game: &ImaginedGame| {
        let seen = game.view().seen_units();
        seen.iter().find(|u| u.id == unit).map(|u| (u.x, u.y))
    };
    if let Some(from) = at(game)
        && seam::step(&game.view(), from, e.home).is_none()
    {
        game.apply_as(rival, Command::GoTo(unit, e.home.0, e.home.1));
    }
    if let Some(from) = at(game)
        && let Some(step) = seam::step(&game.view(), from, e.home)
    {
        game.apply_as(rival, Command::MoveByDirection(unit, step));
    }
}
