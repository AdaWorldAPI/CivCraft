//! `sonata-horizon` plus executed reasoning recipes from
//! `lance-graph-contract`, without any persona.
//!
//! The recipes read evidence from the [`Question`] only. They never change the
//! forecast or the record; the one thing they can change is a `Follow` into a
//! `Scout` when two readings of the rival disagree.

use civcraft_agents::border::evidence::Sight;
use civcraft_agents::border::{
    Answer, GUARD_AT, Horizon, Question, Reply, Stance, Strategist, TACTICAL,
};
use lance_graph_contract::recipe_dispatch::{nan_disqualifier, run_recipes};
use lance_graph_contract::recipe_kernels::ThoughtCtx;

const CALIBRATION: u8 = 10;
const CONTRADICTION: u8 = 11;
const SKEPTICISM: u8 = 21;
// Recipes 4 and 12 are not selected: their kernels at the pinned revision
// reverse and rotate the candidate list; they propose no cause and check no
// sequence.

/// What the recipes did on one question.
#[derive(Debug, Default, PartialEq, Eq)]
struct Run {
    /// Every recipe whose required inputs are grounded.
    eligible: Vec<u8>,
    selected: Vec<u8>,
    ran: Vec<u8>,
    /// Selected, but did not run.
    skipped: Vec<u8>,
    contradiction: bool,
}

impl Run {
    /// One token for reports: no spaces and no `=`.
    fn steps(&self) -> String {
        let list = |ids: &[u8]| {
            if ids.is_empty() {
                "-".to_owned()
            } else {
                ids.iter().map(u8::to_string).collect::<Vec<_>>().join("+")
            }
        };
        format!(
            "eligible:{}/selected:{}/ran:{}/skipped:{}",
            list(&self.eligible),
            list(&self.selected),
            list(&self.ran),
            list(&self.skipped)
        )
    }
}

/// The visit is not over: a unit is near, or we do not know where it went.
fn still_here(q: &Question) -> bool {
    q.units.iter().any(|t| t.sight != Sight::Away)
}

/// The context holds evidence only. A marker with no evidence behind it is NaN
/// or empty, so the dispatch gate disqualifies the recipes that need it.
fn context(q: &Question) -> ThoughtCtx {
    // No candidate scores: the forecast is the chance of war, and nothing in
    // the question says what each option is worth.
    let mut ctx = ThoughtCtx::new(Vec::new());
    ctx.sd = f32::NAN;
    ctx.dissonance = f32::NAN;
    ctx.temperature = f32::NAN;

    // Beliefs are claims about one topic, the rival: "a visit is hostile".
    let topic = q.rival as u32;
    let record = q.record.truth(TACTICAL);
    if let Some((frequency, confidence)) = record {
        ctx.beliefs.push((topic, frequency, confidence));
    }
    // The present visit: one observation, so n / (n + 1) = 0.5.
    if still_here(q) {
        ctx.beliefs.push((topic, 1.0, 0.5));
    }

    ctx.confidence = record.map_or(0.0, |(_, confidence)| confidence);
    // Surprise: the share the forecast leaves open (1 at even odds).
    let chance = f32::from(q.chances[TACTICAL]) / 100.0;
    ctx.free_energy = 1.0 - (2.0 * chance - 1.0).abs();
    ctx
}

/// Selects by the texture of the problem and runs what was selected.
fn think(q: &Question) -> Run {
    let mut ctx = context(q);
    let mut run = Run {
        eligible: (1..=34)
            .filter(|&id| nan_disqualifier(&ctx, id).is_none())
            .collect(),
        ..Run::default()
    };
    if q.record.truth(TACTICAL).is_some() {
        run.selected.push(CALIBRATION);
    }
    if ctx.beliefs.len() >= 2 {
        run.selected.push(CONTRADICTION);
    }
    if q.chances[TACTICAL] >= GUARD_AT {
        run.selected.push(SKEPTICISM);
    }
    // Contradiction goes first, so that the other two read the confidence it
    // leaves behind.
    run.selected.sort_by_key(|&id| (id != CONTRADICTION, id));

    let licensed: Vec<u8> = run
        .selected
        .iter()
        .copied()
        .filter(|id| run.eligible.contains(id))
        .collect();
    for step in run_recipes(&mut ctx, &licensed) {
        if step.outcome.fired {
            run.ran.push(step.id);
            run.contradiction |= step.id == CONTRADICTION && step.outcome.delta_conf < 0.0;
        }
    }
    run.skipped = run
        .selected
        .iter()
        .copied()
        .filter(|id| !run.ran.contains(id))
        .collect();
    run
}

pub struct Recipes;

impl Strategist for Recipes {
    fn decide(&self, q: &Question) -> Answer {
        let run = think(q);
        let mut answer = Horizon.decide(q);
        if run.contradiction
            && answer.reply == Reply::Choose(Stance::Follow)
            && q.options.contains(&Stance::Scout)
        {
            answer = Answer::new(Reply::Choose(Stance::Scout), "contradiction_look");
        }
        answer.steps = run.steps();
        answer
    }

    fn imagines(&self) -> bool {
        Horizon.imagines()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use civcraft_agents::border::evidence::{Record, Track};
    use civcraft_sim::agent_api::{CityId, UnitId};

    fn record(hostile: u16, quiet: u16) -> Record {
        Record {
            rival: 1,
            hostile: [hostile; 3],
            quiet: [quiet; 3],
            censored: 0,
        }
    }

    fn question(record: Record, sights: &[Sight]) -> Question {
        let units = sights
            .iter()
            .zip(1..)
            .map(|(&sight, id)| Track {
                unit: UnitId::new(id),
                at: (3, 3),
                moves: 1,
                seen: 10,
                sight,
            })
            .collect();
        Question {
            episode: 1,
            version: 1,
            turn: 10,
            rival: 1,
            city: CityId::new(1),
            opened: 10,
            due: 15,
            units,
            record,
            chances: record.chances(),
            attitude: None,
            defenders: 1,
            guarded: false,
            last_safe: None,
            options: vec![Stance::Follow, Stance::Guard, Stance::Scout],
            imagined: None,
            effect: None,
        }
    }

    #[test]
    fn no_record_means_no_contradiction_to_look_for() {
        let q = question(record(0, 0), &[Sight::InSight]);
        let run = think(&q);
        assert!(!run.selected.contains(&CONTRADICTION));
        assert!(!run.selected.contains(&CALIBRATION));
        assert!(!run.contradiction);
    }

    #[test]
    fn a_trusted_rival_we_lost_sight_of_is_still_worth_a_look() {
        let q = question(record(0, 7), &[Sight::Unseen]);
        assert_eq!(Horizon.decide(&q).reply, Reply::Choose(Stance::Follow));
        assert!(think(&q).contradiction);
        let answer = Recipes.decide(&q);
        assert_eq!(answer.reply, Reply::Choose(Stance::Scout));
        assert_eq!(answer.reason, "contradiction_look");
    }

    #[test]
    fn without_a_scout_option_the_director_keeps_the_choice() {
        let mut q = question(record(0, 2), &[Sight::InSight]);
        q.options = vec![Stance::Follow, Stance::Guard];
        assert_eq!(Recipes.decide(&q).reply, Reply::Choose(Stance::Follow));
    }

    #[test]
    fn a_visit_that_ended_elsewhere_is_no_contradiction() {
        let q = question(record(0, 7), &[Sight::Away]);
        assert!(!think(&q).contradiction);
    }

    #[test]
    fn hostile_history_agrees_with_a_sighting() {
        let q = question(record(3, 0), &[Sight::InSight]);
        let run = think(&q);
        assert!(run.selected.contains(&CONTRADICTION));
        assert!(!run.contradiction);
        assert_eq!(Recipes.decide(&q).reply, Horizon.decide(&q).reply);
    }

    #[test]
    fn a_guard_is_never_weakened() {
        // Mostly quiet, yet still likely enough for Horizon to guard.
        let q = question(record(1, 2), &[Sight::InSight]);
        assert_eq!(Horizon.decide(&q).reply, Reply::Choose(Stance::Guard));
        assert!(think(&q).contradiction);
        assert_eq!(Recipes.decide(&q).reply, Reply::Choose(Stance::Guard));
    }

    #[test]
    fn steps_keep_the_four_lists_apart() {
        let run = Run {
            eligible: vec![10, 11, 21],
            selected: vec![11, 10],
            ran: vec![11],
            skipped: vec![10],
            contradiction: true,
        };
        assert_eq!(
            run.steps(),
            "eligible:10+11+21/selected:11+10/ran:11/skipped:10"
        );
        let steps = Recipes
            .decide(&question(record(0, 0), &[Sight::Unseen]))
            .steps;
        assert!(steps.ends_with("/selected:21/ran:21/skipped:-"), "{steps}");
        assert!(!steps.contains([' ', '=']));
    }

    #[test]
    fn the_question_is_left_as_it_was() {
        let q = question(record(0, 2), &[Sight::InSight, Sight::Unseen]);
        let before = format!("{q:?}");
        Recipes.decide(&q);
        assert_eq!(format!("{q:?}"), before);
    }
}
