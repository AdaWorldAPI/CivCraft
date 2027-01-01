//! What one more defender would change if the units in sight attacked: the
//! chance that the city holds with and without it, over every turn on which
//! the attack could come. Both are worked out from the same attack, so their
//! difference is the effect of the guard and not of the dice.
//!
//! It is worked out from the game's own combat forecast and spends no imagined
//! turns. Without the order the city is not left alone: once war is on, Sonata
//! hurries defenders by itself, and it keeps no more in peace under the order
//! than it asks for. Counting neither made the order look twice as good as it is.
//!
//! What is left out: retreats, promotions, walls that are built in time, and
//! units that are not in sight.

use super::evidence::{Episode, LEADS, Sight, TACTICAL};
use crate::sonata::{odds, seam};
use civcraft_sim::agent_api::{CombatOdds, OwnUnit, SeatView, UnitId};
use std::collections::BTreeMap;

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
    sonata: &[u8],
    e: &Episode,
    reserve: Option<UnitId>,
) -> Option<Effect> {
    let units = view.units();
    let home = |u: &&OwnUnit| (u.x, u.y) == e.home;
    let stands = |u: &&OwnUnit| u.kind.is_military() && u.kind.stats().defense > 0;
    let mut defenders: Vec<&OwnUnit> = units.iter().filter(home).filter(stands).collect();
    let attackers: Vec<UnitId> = e
        .units
        .iter()
        .filter(|t| t.sight == Sight::InSight)
        .map(|t| t.unit)
        .collect();
    if attackers.is_empty() || defenders.is_empty() {
        return None;
    }
    let garrison = seam::garrison(view, sonata, e.city, usize::from(e.rival))?;
    // The order adds a defender only where it asks for more than Sonata does by
    // itself, and more than stand there.
    let [usual, wanted] = garrison.wants;
    let ordered = wanted > usual.max(defenders.len());
    defenders.sort_by_key(|d| std::cmp::Reverse(d.kind.stats().defense * d.hp));
    defenders.truncate(MOST_DEFENDERS);
    // One row for each attacker: its battle against each defender.
    let mut rows = Vec::new();
    for &a in &attackers {
        let fights: Option<Vec<CombatOdds>> = defenders
            .iter()
            .map(|d| view.combat_odds(a, d.id))
            .collect();
        rows.push(fights?);
    }
    rows.sort_by(|a, b| b[0].attacker_wins.total_cmp(&a[0].attacker_wins));
    rows.truncate(MOST_ATTACKERS);
    let spare = reserve.and_then(|id| units.iter().find(|u| u.id == id));
    let now = view.turn();
    let march = spare.and_then(|u| view.travel_turns(u.id, e.home.0, e.home.1));
    let ready = march.map_or(BUILD_TURNS, |turns| turns.max(0) as u32);
    // Who is not there yet fights as the best one there would, by its own
    // defence: walls, terrain and size are the city's.
    let model = defenders.iter().max_by_key(|d| d.kind.stats().defense)?;
    let place = defenders.iter().position(|d| d.id == model.id)?;
    let like = |defense: i32| f64::from(defense) / f64::from(model.kind.stats().defense);
    let joins = like(spare.unwrap_or(model).kind.stats().defense);
    let trained = garrison.trains.map(|kind| like(kind.stats().defense));
    let health = |d: &OwnUnit| (d.hp, d.hp.max(d.kind.stats().hp));
    let new = (model.kind.stats().hp, model.kind.stats().hp);
    let siege = |guarded: bool, turns: u32| {
        let more = usize::from(guarded && ordered);
        let shares = std::iter::repeat_n(joins, more)
            .chain(trained)
            .collect::<Vec<_>>();
        Siege {
            attack: rows.iter().map(|r| f64::from(r[0].attack)).collect(),
            defense: rows
                .iter()
                .map(|r| {
                    let there = r.iter().map(|o| f64::from(o.defense));
                    let coming = shares.iter().map(|s| f64::from(r[place].defense) * s);
                    there.chain(coming).collect()
                })
                .collect(),
            health: defenders
                .iter()
                .map(|d| health(d))
                .chain(std::iter::repeat_n(new, shares.len()))
                .collect(),
            stand: defenders.len() + more,
            hurried: garrison.hurried.min(trained.len()),
            garrison: &garrison,
            warned: turns.min(seam::WARNED).saturating_sub(1),
        }
        .holds(&rows.iter().map(|r| r[0].attacker_hp).collect::<Vec<_>>())
    };
    // The attack comes on any turn from the first possible one until due.
    let first = e.arrival(view, now)?.saturating_sub(now);
    let last = first.max(LEADS[TACTICAL]);
    // A later attack leaves Sonata more turns to hurry somebody, up to those on
    // which it answers a threat at all.
    let (mut alone, mut gains) = (0., Vec::new());
    let mut before = None;
    for turn in first..=last {
        let warned = turn.min(seam::WARNED);
        let (without, with) = match before {
            Some((same, chances)) if same == warned => chances,
            _ => (siege(false, turn), siege(true, turn)),
        };
        before = Some((warned, (without, with)));
        alone += without;
        gains.push(if ready <= turn { with - without } else { 0. });
    }
    let turns = gains.len() as f64;
    let (alone, mean) = (alone / turns, gains.iter().sum::<f64>() / turns);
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
/// More than these are not worked out: only the strongest count.
const MOST_ATTACKERS: usize = 5;
const MOST_DEFENDERS: usize = 4;
/// Turns of attack in a row that are worked out.
const STRIKES: usize = 3;

/// An attack on a city that lasts for some turns. On each, every attacker that
/// is left strikes once, and the best defender meets it. Wounds stay, and the
/// city heals its own.
struct Siege<'a> {
    attack: Vec<f64>,
    /// `defense[a][d]` of defender `d` against attacker `a`, first those who
    /// stand there and then those who are still to be trained, in order.
    defense: Vec<Vec<f64>>,
    /// Hit points now and in full health.
    health: Vec<(i32, i32)>,
    stand: usize,
    hurried: usize,
    garrison: &'a seam::Garrison,
    /// Turns on which Sonata can hurry a defender who is there in time.
    warned: u32,
}

/// Hit points of both sides, 0 for the fallen and for who is not there yet.
/// They are kept in order, so that the sums come out the same in every run.
type Sides = (Vec<i32>, Vec<i32>);

impl Siege<'_> {
    fn holds(&self, attackers: &[i32]) -> f64 {
        let mut there: Vec<i32> = self.health.iter().map(|h| h.0).collect();
        there[self.stand..].fill(0);
        let mut sides = (attackers.to_vec(), there);
        let mut next = self.stand;
        for _ in 0..self.warned {
            if self.hurries(&sides, next, false) {
                self.arrive(&mut sides, next);
                next += 1;
            }
        }
        // Who is hurried on the turn before the attack comes after it.
        let coming = self.hurries(&sides, next, true);
        self.turn(0, sides, (next, coming), &mut BTreeMap::new())
    }

    fn hurries(&self, (attackers, there): &Sides, next: usize, imminent: bool) -> bool {
        let left = attackers.iter().filter(|&&hp| hp > 0).count();
        let have = there.iter().filter(|&&hp| hp > 0).count();
        // Sonata judges by its best defender, in full health.
        let best = (0..self.stand).min_by(|&a, &b| self.beaten(a).total_cmp(&self.beaten(b)));
        next < self.stand + self.hurried
            && left > 0
            && best
                .is_some_and(|d| seam::short(self.garrison, left, self.beaten(d), have, imminent))
    }

    /// The chance that the first attacker beats this defender.
    fn beaten(&self, d: usize) -> f64 {
        let full = self.health[d].1;
        odds::p_win(self.attack[0], self.defense[0][d], full, full)
    }

    fn arrive(&self, sides: &mut Sides, next: usize) {
        sides.1[next] = self.health[next].1;
    }

    fn turn(
        &self,
        turn: usize,
        sides: Sides,
        train: (usize, bool),
        known: &mut BTreeMap<(usize, Sides, (usize, bool)), f64>,
    ) -> f64 {
        if sides.1.iter().all(|&hp| hp == 0) {
            return 0.;
        }
        if turn == STRIKES || sides.0.iter().all(|&hp| hp == 0) {
            return 1.;
        }
        let key = (turn, sides, train);
        if let Some(&chance) = known.get(&key) {
            return chance;
        }
        let mut now = BTreeMap::from([(key.1.clone(), 1.)]);
        for a in 0..self.attack.len() {
            let mut then = BTreeMap::new();
            for (sides, chance) in now {
                self.strike(a, sides, chance, &mut then);
            }
            now = then;
        }
        let (next, coming) = train;
        let mut holds = 0.;
        for (mut sides, chance) in now {
            if sides.1.iter().all(|&hp| hp == 0) {
                continue;
            }
            for (hp, &(_, full)) in sides.1.iter_mut().zip(&self.health) {
                if *hp > 0 {
                    *hp = hp.saturating_add(self.garrison.heals).min(full);
                }
            }
            let mut next = next;
            if coming {
                self.arrive(&mut sides, next);
                next += 1;
            }
            let hurries = self.hurries(&sides, next, true);
            holds += chance * self.turn(turn + 1, sides, (next, hurries), known);
        }
        known.insert(key, holds);
        holds
    }

    /// Attacker `a` strikes once, if it and somebody to meet it are left.
    fn strike(&self, a: usize, sides: Sides, chance: f64, then: &mut BTreeMap<Sides, f64>) {
        let power = |d: &usize| self.defense[a][*d] * f64::from(sides.1[*d]);
        let standing = (0..sides.1.len()).filter(|&d| sides.1[d] > 0);
        let best = standing.max_by(|x, y| power(x).total_cmp(&power(y)));
        let (Some(d), true) = (best, sides.0[a] > 0) else {
            *then.entry(sides).or_default() += chance;
            return;
        };
        let ends = odds::endings(self.attack[a], self.defense[a][d], sides.0[a], sides.1[d]);
        for (attacker, defender, p) in ends {
            let mut after = sides.clone();
            (after.0[a], after.1[d]) = (attacker, defender);
            *then.entry(after).or_default() += chance * p;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Siege, seam::Garrison};
    use civcraft_sim::agent_api::UnitKind;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} is not {b}");
    }

    fn garrison() -> Garrison {
        Garrison {
            wants: [1, 2],
            weight: 1.,
            trains: [UnitKind::Warrior, UnitKind::Spearman],
            hurried: 0,
            heals: 1,
        }
    }

    /// Attackers of strength 1 with one hit point each, so that a battle is one
    /// round, and defenders who are beaten in it with a chance of one half.
    fn siege(g: &Garrison, attackers: usize, stand: usize, hurried: usize, warned: u32) -> f64 {
        let all = stand + hurried;
        Siege {
            attack: vec![1.; attackers],
            defense: vec![vec![1.; all]; attackers],
            health: vec![(1, 1); all],
            stand,
            hurried,
            garrison: g,
            warned,
        }
        .holds(&vec![1; attackers])
    }

    #[test]
    fn whoever_wins_strikes_again_on_the_next_turn() {
        let g = garrison();
        close(siege(&g, 1, 1, 0, 0), 0.5);
        close(siege(&g, 2, 1, 0, 0), 0.25);
        // One attacker has to win twice, and the second time on the next turn.
        close(siege(&g, 1, 2, 0, 0), 0.75);
        // Two against two: both win at once, or one of them wins again.
        close(siege(&g, 2, 2, 0, 0), 1. - 0.25 - 0.5 * 0.5);
        // Nobody stands there.
        close(siege(&g, 1, 0, 0, 0), 0.);
    }

    #[test]
    fn a_city_that_is_warned_hurries_a_defender_and_an_unwarned_one_is_too_late() {
        let g = garrison();
        // One attacker who wins every second time calls for two defenders.
        close(siege(&g, 1, 1, 1, 1), 0.75);
        close(siege(&g, 1, 1, 1, 0), 0.5);
        // Whoever has two already hurries one only for the first who falls: he
        // comes after the next attack, which is too late for a single attacker.
        assert!(siege(&g, 1, 2, 1, 1) >= siege(&g, 1, 2, 0, 1));
        // Three attackers call for three, and the city has time for one.
        assert!(siege(&g, 3, 1, 2, 1) > siege(&g, 3, 1, 0, 1));
        // Seven call for five. A city that lacks four gives up until it is struck.
        close(siege(&g, 7, 1, 2, 1), siege(&g, 7, 1, 2, 0));
    }
}
