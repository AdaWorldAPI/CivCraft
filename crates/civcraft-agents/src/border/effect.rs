//! What one more defender would change if the units in sight attacked: the
//! chance that the city holds with and without it, over every turn on which
//! the attack could come. Both are worked out from the same attack, so their
//! difference is the effect of the guard and not of the dice.
//!
//! It is worked out from the game's own combat forecast and spends no imagined
//! turns. Three simplifications make it optimistic about both options: each
//! attacker strikes once, wounds do not carry over to the next battle, and only
//! units in sight attack.

use super::evidence::{Episode, LEADS, Sight, TACTICAL};
use crate::sonata::{odds, seam};
use civcraft_sim::agent_api::{CombatOdds, OwnUnit, SeatView, UnitId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    /// The chance the city holds against an attack, on average over its turn.
    pub follow: f64,
    pub guard: f64,
    /// The least and most the guard adds, depending on that turn.
    pub low: f64,
    pub high: f64,
    /// What the city is worth to us, in shields.
    pub worth: f64,
    /// A soldier without another job can be that defender.
    pub spare: bool,
}

impl Effect {
    pub fn gain(&self) -> f64 {
        self.guard - self.follow
    }
}

/// `None` when no unit is in sight, or one of the battles cannot be forecast:
/// the effect is then unknown, which is neither zero nor certain.
pub(super) fn of_a_guard(
    view: &SeatView<'_>,
    e: &Episode,
    reserve: Option<UnitId>,
) -> Option<Effect> {
    let units = view.units();
    let home = |u: &&OwnUnit| (u.x, u.y) == e.home;
    let stands = |u: &&OwnUnit| u.kind.is_military() && u.kind.stats().defense > 0;
    let defenders: Vec<&OwnUnit> = units.iter().filter(home).filter(stands).collect();
    let attackers: Vec<UnitId> = e
        .units
        .iter()
        .filter(|t| t.sight == Sight::InSight)
        .map(|t| t.unit)
        .collect();
    if attackers.is_empty() || defenders.is_empty() {
        return None;
    }
    // One row for each attacker: its chance against each defender, best first.
    let mut rows = Vec::new();
    for &a in &attackers {
        let fights: Option<Vec<CombatOdds>> = defenders
            .iter()
            .map(|d| view.combat_odds(a, d.id))
            .collect();
        rows.push(fights?);
    }
    let spare = reserve.and_then(|id| units.iter().find(|u| u.id == id));
    let now = view.turn();
    let march = spare.and_then(|u| view.travel_turns(u.id, e.home.0, e.home.1));
    // The defender the guard brings fights as the best one there would, by its
    // own defence: walls, terrain and size are the city's. Without a spare
    // soldier, the city builds one like it, and the builder needs a while.
    let model = defenders.iter().max_by_key(|d| d.kind.stats().defense)?;
    let place = defenders.iter().position(|d| d.id == model.id)?;
    let share = spare.map_or(1., |u| {
        f64::from(u.kind.stats().defense) / f64::from(model.kind.stats().defense)
    });
    let ready = march.map_or(BUILD_TURNS, |turns| turns.max(0) as u32);
    let chances = |guarded: bool| -> Vec<Vec<f64>> {
        rows.iter()
            .map(|row| {
                let mut line: Vec<f64> = row.iter().map(|o| o.attacker_wins).collect();
                if guarded {
                    let o = &row[place];
                    line.push(odds::p_win(
                        f64::from(o.attack),
                        f64::from(o.defense) * share,
                        o.attacker_hp,
                        model.kind.stats().hp,
                    ));
                }
                line.sort_by(f64::total_cmp);
                line
            })
            .collect()
    };
    let (alone, joined) = (holds(&chances(false)), holds(&chances(true)));
    // The attack comes on any turn from the first possible one until due.
    let first = e.arrival(view, now)?.saturating_sub(now);
    let last = first.max(LEADS[TACTICAL]);
    let gains: Vec<f64> = (first..=last)
        .map(|turn| if ready <= turn { joined - alone } else { 0. })
        .collect();
    let mean = gains.iter().sum::<f64>() / gains.len() as f64;
    Some(Effect {
        follow: alone,
        guard: alone + mean,
        low: gains.iter().copied().fold(f64::INFINITY, f64::min),
        high: gains.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        worth: seam::worth(view, e.city),
        spare: spare.is_some(),
    })
}

/// A provisional guess at how long a city takes to train a defender.
const BUILD_TURNS: u32 = 5;

/// The chance that some defender is left when every attacker has struck once.
/// `chances[a]` are attacker `a`'s chances against the defenders, the hardest
/// first, which is the order the game sends them out.
fn holds(chances: &[Vec<f64>]) -> f64 {
    let defenders = chances.first().map_or(0, Vec::len);
    // `beaten[k]`: the chance that exactly `k` defenders have fallen so far.
    let mut beaten = vec![0.; defenders + 1];
    beaten[0] = 1.;
    for row in chances {
        for k in (0..defenders).rev() {
            let falls = beaten[k] * row[k];
            beaten[k] -= falls;
            beaten[k + 1] += falls;
        }
    }
    1. - beaten[defenders]
}

#[cfg(test)]
mod tests {
    use super::holds;

    #[test]
    fn a_second_defender_halves_nothing_but_the_ways_to_fall() {
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} is not {b}");
        // One battle, and two tries against one defender.
        close(holds(&[vec![0.3]]), 0.7);
        close(holds(&[vec![0.3], vec![0.3]]), 0.49);
        // Two defenders fall only if both attackers win.
        close(holds(&[vec![0.3, 0.5], vec![0.3, 0.5]]), 1. - 0.3 * 0.5);
        // Fewer attackers than defenders cannot take the city.
        close(holds(&[vec![0.9, 0.9]]), 1.);
        // An undefended city falls.
        close(holds(&[vec![]]), 0.);
    }
}
