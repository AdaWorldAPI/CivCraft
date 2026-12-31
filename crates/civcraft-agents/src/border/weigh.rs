//! The second experimental policy. It keeps four quantities apart and only
//! multiplies them at the end: how likely war is, what a guard would change if
//! it came, what the city is worth, and what the guard costs.

use super::evidence::Record;
use super::{Answer, Question, Reply, Stance, Strategist, TACTICAL};

/// War within 2, 5 and 20 turns after one, two, and three or more soldiers
/// came near, in hundredths. Measured with the pass-through on seeds
/// 91001–91016 (1,524 visits judged at 5 turns, 34 wars). On seeds 93001–93016
/// the number of soldiers no longer told war from quiet, so only the overall
/// level of these rates is worth anything. They stay as they were measured.
const RATES: [[f64; 3]; 3] = [[0.6, 1.4, 5.4], [1.8, 2.7, 5.9], [5.2, 7.0, 15.0]];

/// What a guard costs in shields: a soldier with no other job is tied to the
/// city for a while, and otherwise one has to be trained. Provisional.
const COST_OF_A_SPARE: f64 = 0.25;
const COST_OF_A_RECRUIT: f64 = 20.;

pub struct Weigh;

fn rates(units: usize) -> [f64; 3] {
    RATES[units.clamp(1, 3) - 1]
}

impl Strategist for Weigh {
    fn decide(&self, q: &Question) -> Answer {
        let choose = |stance, reason| Answer::new(Reply::Choose(stance), reason);
        if q.guarded {
            return choose(Stance::Follow, "keeping_guard");
        }
        if q.all_away() {
            return choose(Stance::Follow, "seen_elsewhere");
        }
        let Some(effect) = q.effect else {
            // Not knowing is a reason to look, not a reason to be afraid.
            return if q.options.contains(&Stance::Scout) {
                choose(Stance::Scout, "effect_unknown")
            } else {
                choose(Stance::Follow, "effect_unknown_no_scout")
            };
        };
        let likely = rates(q.units.len())[TACTICAL] / 100.;
        let cost = if effect.spare {
            COST_OF_A_SPARE
        } else {
            COST_OF_A_RECRUIT
        };
        if effect.gain() <= 0. {
            choose(Stance::Follow, "guard_changes_nothing")
        } else if likely * effect.gain() * effect.worth > cost {
            choose(Stance::Guard, "worth_its_cost")
        } else {
            choose(Stance::Follow, "not_worth_its_cost")
        }
    }

    fn chances(&self, _: &Record, units: usize) -> [u8; 3] {
        rates(units).map(|rate| rate.round() as u8)
    }

    fn weighs(&self) -> bool {
        true
    }
}
