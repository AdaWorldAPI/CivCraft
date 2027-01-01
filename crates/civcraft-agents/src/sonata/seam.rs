//! What a policy outside Sonata may ask of it ([`Orders`]), and the few facts
//! it needs to ask well. Sonata's tactics carry the orders out: an order can
//! raise a garrison and lend one spare soldier, never skip a legal check.

use super::constants::{K_CAPITAL, K_SIZE, THREAT_AGGRESSION, THREAT_TURNS};
use super::{Memory, campaigns, defense, geometry::Grid, memory::Role, plans};
use civcraft_sim::agent_api::{Building, CityId, Production, SeatView, UnitId, UnitKind};
use serde::{Deserialize, Serialize};

type Tile = (i32, i32);

/// The city that keeps one more defender, as on the front of a hostile rival,
/// and the soldier Sonata leaves alone while it scouts. The default asks for
/// nothing and leaves every decision as it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Orders {
    pub guard: Option<Tile>,
    pub scout: Option<UnitId>,
}

pub(crate) fn distance(view: &SeatView<'_>, a: Tile, b: Tile) -> i32 {
    Grid::new(view).distance(a, b)
}

/// What a city is worth, in shields, on the scale Sonata values targets by.
pub(crate) fn worth(view: &SeatView<'_>, city: CityId) -> f64 {
    let Some(details) = view.city_details(city) else {
        return 0.;
    };
    let capital = details.buildings.contains(&Building::PALACE);
    K_SIZE * f64::from(details.size) + if capital { K_CAPITAL } else { 0. }
}

/// The step from `from` towards the adjacent `to`.
pub(crate) fn step(view: &SeatView<'_>, from: Tile, to: Tile) -> Option<usize> {
    campaigns::direction(view, from, to)
}

/// Healthy soldiers with no job but the reserve, in sight of nobody's plans.
pub(crate) fn spare(view: &SeatView<'_>, notes: &[u8]) -> Vec<(UnitId, UnitKind, Tile)> {
    let memory = Memory::read(notes);
    view.units()
        .into_iter()
        .filter(|u| {
            super::defense::city_defender(u.kind)
                && u.moves_left > 0
                && u.hp >= u.kind.stats().hp
                && memory
                    .assignment(u.id)
                    .is_some_and(|job| job.role == Role::Reserve)
        })
        .map(|u| (u.id, u.kind, (u.x, u.y)))
        .collect()
}

/// From so many turns before an attack on Sonata answers it.
pub(crate) const WARNED: u32 = THREAT_TURNS as u32;

/// What Sonata does for a city by itself, for a forecast of an attack on it.
pub(crate) struct Garrison {
    /// The defenders it wants there now, without a guard order and with one.
    pub wants: [usize; 2],
    /// How much heavier than its chance to win it counts an attacker.
    pub weight: f64,
    /// What the city trains first and then, and how many it can hurry.
    pub trains: [UnitKind; 2],
    pub hurried: usize,
    /// Hit points that its defenders recover in a turn without moving.
    pub heals: i32,
}

pub(crate) fn garrison(
    view: &SeatView<'_>,
    notes: &[u8],
    city: CityId,
    rival: usize,
) -> Option<Garrison> {
    let mut memory = Memory::read(notes);
    let cities = view.cities();
    let at = cities.iter().position(|c| c.id == city)?;
    let town = &cities[at];
    let best = plans::best_defender(town)?;
    let wants = [None, Some((town.x, town.y))].map(|guard| {
        memory.orders.guard = guard;
        defense::assess(view, &memory, &cities)[at].need
    });
    let trains = match town.production {
        Production::Unit(kind) if defense::city_defender(kind) => [kind, best],
        _ => [best; 2],
    };
    let barracks = view
        .city_details(city)
        .is_some_and(|details| details.buildings.contains(&Building::BARRACKS));
    Some(Garrison {
        wants,
        weight: 1. + THREAT_AGGRESSION * defense::aggression(view, &memory.rivals, rival),
        trains,
        hurried: defense::hurried(view, town, &trains),
        // As `unit_recovery.rs` has it: all of them in a city with Barracks.
        heals: if barracks { i32::MAX } else { 2 },
    })
}

/// How many defenders a city with `have` still asks for when `attackers` are
/// in reach, each of whom beats its best defender with the chance `beaten`.
/// One that lacks too many gives up, unless they attack on the next move.
pub(crate) fn short(
    g: &Garrison,
    attackers: usize,
    beaten: f64,
    have: usize,
    imminent: bool,
) -> bool {
    let need = defense::defenders_needed(attackers as f64 * beaten * g.weight, 1);
    have < need && (imminent || need - have <= super::constants::RUSH_MAX_GAP)
}

/// A tile beside `target` that we may stand on without trespassing, the
/// nearest to `from`.
pub(crate) fn lookout(view: &SeatView<'_>, target: Tile, from: Tile) -> Option<Tile> {
    let grid = Grid::new(view);
    let ours = view.seat();
    let standable = |&(x, y): &Tile| {
        view.tile(x, y)
            .is_some_and(|t| !t.terrain.is_water() && t.owner.is_none_or(|owner| owner == ours))
            && !view.seen_units().iter().any(|u| (u.x, u.y) == (x, y))
    };
    std::iter::once(target)
        .chain(grid.ring(target, 1))
        .filter(standable)
        .min_by_key(|&tile| (grid.distance(from, tile), tile))
}
