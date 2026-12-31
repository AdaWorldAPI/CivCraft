//! What a policy outside Sonata may ask of it ([`Orders`]), and the few facts
//! it needs to ask well. Sonata's tactics carry the orders out: an order can
//! raise a garrison and lend one spare soldier, never skip a legal check.

use super::constants::{K_CAPITAL, K_SIZE};
use super::{Memory, campaigns, geometry::Grid, memory::Role};
use civcraft_sim::agent_api::{Building, CityId, SeatView, UnitId, UnitKind};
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
