//! What the played-out lanes of one decision may claim. This crate knows no game: whoever uses
//! it fixes a goal, such as "the city is still ours", and says which games kept it.
//!
//! `W0` is what was done and `W1..=63` the alternatives. A lane is certified as `Causes` only
//! if it kept the goal clearly more often than `W0` in two trials with separate dice.
//! "Clearly" is an exact paired test: every lane plays the same seeds, so only the seeds on
//! which two lanes differ count. `CertificationModel::causes` has no such test of its own.

use causal_edge::{CausalEdge64, CausalMask, Orientation, PlasticityState};
use lance_graph_contract::band_reading::EdgeProvenance;
use lance_graph_contract::causal_audit::SupportBasis;
use lance_graph_contract::certification::ModelBuilder;
use lance_graph_contract::class_view::ClassId;
use lance_graph_contract::epistemic_state5::{
    Certification3, Epi5Declarations, Epi5Gen, Epi5Reading, EpistemicState5, Topology2,
};
use lance_graph_contract::rail_geometry::RailAxis;
use lance_graph_planner::pearl::{Edit, Evidence, Reading, reason, revise};
use lance_graph_thought_git::resolve::{Decision, decide};
use lance_graph_thought_git::slots::{Eviction, SlotPool};

/// Games of a lane in its first trial, and in the second, which only a clear first one gets.
pub const GAMES: [usize; 2] = [32, 96];
/// Chance alone must give such a difference less often than this.
pub const CHANCE: f64 = 0.01;

const DECISION: u8 = 0;
const LEADS_TO: u8 = 1;
const KEPT: u8 = 1;
const CLASS: ClassId = 0x1801;
const RAIL: RailAxis = RailAxis::Taxonomy;

/// Whether each game of a trial kept the goal, by seed.
pub type Outcomes = Vec<bool>;
/// The trials of a lane.
pub type Trials = Vec<Outcomes>;

#[must_use]
pub fn kept(games: &[bool]) -> usize {
    games.iter().filter(|kept| **kept).count()
}

/// On how many seeds `other` did better than `given`, and worse.
#[must_use]
pub fn changed(given: &[bool], other: &[bool]) -> (usize, usize) {
    let pairs = || given.iter().zip(other);
    (
        pairs().filter(|(a, b)| !**a && **b).count(),
        pairs().filter(|(a, b)| **a && !**b).count(),
    )
}

/// How often a fair coin falls at least this far to the better side.
#[must_use]
pub fn by_chance((better, worse): (usize, usize)) -> f64 {
    let n = better + worse;
    let mut term = 0.5f64.powi(n as i32);
    let mut sum = 0.0;
    for k in 0..=n {
        if k >= better {
            sum += term;
        }
        term *= (n - k) as f64 / (k + 1) as f64;
    }
    sum
}

#[must_use]
pub fn clearly_better(given: &[bool], other: &[bool]) -> bool {
    by_chance(changed(given, other)) < CHANCE
}

/// The edge of a lane: how often it kept the goal, and `n/(n+1)` for that many games.
fn edge(games: &[bool]) -> CausalEdge64 {
    let n = games.len() as f64;
    let byte = |x: f64| (x * 255.0).round() as u8;
    let open = EpistemicState5::new(
        Epi5Gen::V1,
        Topology2::IndirectUnknown,
        Certification3::Open,
    );
    CausalEdge64::pack_v2(
        DECISION,
        LEADS_TO,
        KEPT,
        byte(kept(games) as f64 / n.max(1.0)),
        byte(n / (n + 1.0)),
        CausalMask::PO,
        Orientation::Core,
        PlasticityState::ALL_FROZEN,
    )
    .with_epistemic_raw5(open.raw())
}

#[must_use]
pub fn certification(edge: CausalEdge64) -> Certification3 {
    EpistemicState5::decode(Epi5Gen::V1, edge.epistemic_raw5())
        .map_or(Certification3::Open, |s| s.certification())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    /// The edges of all lanes, `W0` first; the pool has set each one's lane.
    pub edges: Vec<CausalEdge64>,
    /// The certified lane that lands. `None` without one, when two are equally good, or when
    /// the best still misses the goal more often than not.
    pub lane: Option<u8>,
}

impl Verdict {
    /// The lanes that are certified, best or not.
    pub fn causes(&self) -> impl Iterator<Item = u8> {
        let certified = |e: &&CausalEdge64| certification(**e) == Certification3::Causes;
        self.edges.iter().filter(certified).map(|e| e.w_slot())
    }
}

/// Puts the outcomes of the lanes into their edges and certifies what two trials showed. The
/// lanes are freed again.
///
/// # Panics
/// With more than 63 other lanes, or more games than [`GAMES`] allows.
pub fn judge(pool: &mut SlotPool, given: &Trials, others: &[Trials]) -> Verdict {
    assert!(others.len() <= 63);
    let mut declarations = Epi5Declarations::new();
    let generation = Epi5Gen::V1;
    declarations.declare(CLASS, RAIL, Epi5Reading { generation });
    let reading = Reading {
        declarations: &declarations,
        class: CLASS,
        rail: RAIL,
        provenance: EdgeProvenance::V2Stamped,
    };
    let mut edges = vec![edge(&given.concat())];
    let mut slots = Vec::new();
    for (thought, other) in others.iter().enumerate() {
        // Room for two lanes of 32 and 96 games.
        let mut population = ModelBuilder::<[u64; 4]>::default();
        let mut sources = Vec::new();
        for (trial, (a, b)) in given.iter().zip(other).enumerate() {
            population.arm(false, a.len() as u32, kept(a) as u32);
            population.arm(true, b.len() as u32, kept(b) as u32);
            if clearly_better(a, b) {
                sources.push(trial as u64 + 1);
            }
        }
        population.sources(SupportBasis::InterventionBacked, &sources);
        let evidence = Evidence {
            model: &population.build(),
            chain: None,
        };
        let measured = reason(edge(&other.concat()), &evidence, Edit::None);
        let measured = revise(&measured, reading).expect("a declared reading");
        let (slot, _) = pool.branch(thought as u32, None).expect("a branch of W0");
        pool.set_edge(slot, measured).expect("a live lane");
        edges.push(pool.edge(slot).expect("a live lane"));
        slots.push(slot);
    }
    let certified = |e: &&CausalEdge64| certification(**e) == Certification3::Causes;
    let offers = edges.iter().filter(certified);
    let lane = match decide(offers.map(|e| (e.w_slot(), e.w_slot(), Some(*e)))) {
        Decision::Lands { value, .. } => Some(value),
        Decision::Open => None,
    };
    for slot in slots {
        pool.free(slot).expect("a live lane");
    }
    Verdict { edges, lane }
}

#[must_use]
pub fn lanes() -> SlotPool {
    SlotPool::new(Eviction::Fifo)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two trials in which so many of 32 games keep the goal, at the same rate in 96.
    fn games(kept: usize) -> Trials {
        GAMES
            .map(|n| (0..n).map(|i| i < kept * n / 32).collect())
            .into()
    }

    #[test]
    fn the_paired_test_is_exact() {
        assert!((by_chance((0, 0)) - 1.0).abs() < 1e-12);
        assert!((by_chance((3, 1)) - 5.0 / 16.0).abs() < 1e-12);
        assert!((by_chance((7, 0)) - 1.0 / 128.0).abs() < 1e-12);
        assert_eq!(
            changed(&[true, false, false], &[false, true, false]),
            (1, 1)
        );
        // Six seeds are 1.6 %, seven 0.8 %.
        assert!(!clearly_better(&games(0)[0], &games(6)[0]));
        assert!(clearly_better(&games(0)[0], &games(7)[0]));
    }

    #[test]
    fn two_clear_trials_make_a_cause_and_one_does_not() {
        let mut pool = lanes();
        let found = judge(&mut pool, &games(2), &[games(4), games(25), games(0)]);
        assert_eq!(found.lane, Some(2));
        assert_eq!(found.causes().collect::<Vec<_>>(), [2]);
        let w: Vec<u8> = found.edges.iter().map(|e| e.w_slot()).collect();
        assert_eq!(w, [0, 1, 2, 3]);
        assert_eq!(found.edges[2].frequency_u8(), 199);

        let once = judge(
            &mut pool,
            &games(0)[..1].to_vec(),
            &[games(30)[..1].to_vec()],
        );
        assert_eq!(once.causes().count(), 0);
        let mut not_again = games(30);
        not_again[1] = vec![false; GAMES[1]];
        assert_eq!(
            judge(&mut pool, &games(0), &[not_again]).causes().count(),
            0
        );
        assert_eq!(pool.live(), 0);
    }

    #[test]
    fn a_tie_and_a_poor_best_stay_open() {
        let mut pool = lanes();
        let two = judge(&mut pool, &games(0), &[games(30), games(30)]);
        assert_eq!((two.causes().count(), two.lane), (2, None));
        // Better than nothing, yet the goal is missed in two games of three.
        let poor = judge(&mut pool, &games(0), &[games(10)]);
        assert_eq!((poor.causes().count(), poor.lane), (1, None));
    }
}
