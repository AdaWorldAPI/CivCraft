//! The first experimental policy: how likely war is comes from what became of
//! this rival's earlier visits, and what to do about it from whether the city
//! would hold. It keeps both apart, and it keeps looking after units it can no
//! longer see.

use super::{Answer, Question, Reply, Stance, Strategist, TACTICAL};

/// The chance of war within the tactical lead, in hundredths, from which a
/// city that would fall gets a defender, and from which a lost unit is worth a
/// look. Provisional: with no history the chance is 25, after two quiet visits
/// 16, after seven 9.
pub const GUARD_AT: u8 = 20;
const LOOK_AT: u8 = 10;

pub struct Horizon;

impl Strategist for Horizon {
    fn decide(&self, q: &Question) -> Answer {
        let chance = q.chances[TACTICAL];
        let choose = |stance, reason| Answer::new(Reply::Choose(stance), reason);
        if q.all_away() {
            return choose(Stance::Follow, "seen_elsewhere");
        }
        // Without an imagined answer, take the attack to be dangerous.
        let falls = q.imagined.is_none_or(|i| !i.follow_holds);
        if !q.guarded && chance >= GUARD_AT && falls {
            return choose(Stance::Guard, "likely_and_exposed");
        }
        if q.unseen() > 0 && chance >= LOOK_AT {
            return if q.options.contains(&Stance::Scout) {
                choose(Stance::Scout, "lost_sight")
            } else {
                choose(Stance::Follow, "lost_sight_no_scout")
            };
        }
        choose(
            Stance::Follow,
            if q.guarded {
                "keeping_guard"
            } else if chance < GUARD_AT {
                "trusted"
            } else {
                "city_holds"
            },
        )
    }

    fn imagines(&self) -> bool {
        true
    }
}
