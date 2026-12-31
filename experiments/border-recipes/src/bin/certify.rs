//! Asks lance-graph's certification folds what our border evidence earns, and
//! writes the answer into `CausalEdge64` bits 59..63 (`EpistemicState5`).
//!
//!     python3 units.py --visits ... > units.txt
//!     cargo run --release --bin certify -- units.txt
//!
//! Observation (projection `SO`) can reach `CausalCandidate` at most. Only
//! executed arms (`PO`) can reach `Causes`. The folds compare rates and do not
//! test them against chance, so every relation is also certified with its
//! exposure shuffled: the share of shuffles that earn as much says how much the
//! certificate is worth.

use causal_edge::CausalEdge64;
use causal_edge::edge::InferenceType;
use causal_edge::orientation::Orientation;
use causal_edge::pearl::CausalMask;
use causal_edge::plasticity::PlasticityState;
use lance_graph_contract::causal_audit::SupportBasis;
use lance_graph_contract::certification::{CertificationModel, ModelBuilder, PopulationMask};
use lance_graph_contract::epistemic_state5::{Certification3, Epi5Gen, EpistemicState5, Topology2};
use lance_graph_contract::revision::EvidenceMask;

/// Room for 8,192 units.
type Mask = [u64; 128];
const SHUFFLES: u32 = 2000;

struct Visit {
    source: u64,
    stratum: usize,
    independent: bool,
    force: u32,
    history: bool,
    attitude: String,
    war: bool,
}

struct Arm {
    source: u64,
    guarded: bool,
    held: bool,
}

fn read(text: &str) -> (Vec<Visit>, Vec<Arm>) {
    let (mut visits, mut arms) = (Vec::new(), Vec::new());
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| f[i].parse::<u64>().expect("a number");
        match f[0] {
            "visit" => visits.push(Visit {
                source: n(1),
                stratum: n(2) as usize,
                independent: n(3) == 1,
                force: n(4) as u32,
                history: n(5) == 1,
                attitude: f[6].to_owned(),
                war: n(7) == 1,
            }),
            "arm" => arms.push(Arm {
                source: n(1),
                guarded: n(2) == 1,
                held: n(3) == 1,
            }),
            other => panic!("unknown unit {other}"),
        }
    }
    (visits, arms)
}

fn insert(mask: &mut Mask, i: usize) {
    let unit = Mask::unit(i as u32).expect("more units than the mask holds");
    *mask = mask.union(&unit);
}

/// The visits as one sealed population. A sighting always precedes the war.
fn observed(visits: &[Visit], exposed: &[bool]) -> CertificationModel<Mask> {
    let mut b = ModelBuilder::<Mask>::default();
    let mut sources: Vec<u64> = visits.iter().map(|v| v.source).collect();
    sources.sort_unstable();
    sources.dedup();
    b.sources(SupportBasis::DirectlyObserved, &sources);
    let m = b.model_mut();
    m.clean = Mask::empty();
    for (i, v) in visits.iter().enumerate() {
        insert(&mut m.universe, i);
        insert(&mut m.ordered, i);
        insert(&mut m.strata[v.stratum], i);
        if exposed[i] {
            insert(&mut m.exposed, i);
        }
        if v.war {
            insert(&mut m.outcome, i);
        }
        if v.independent {
            insert(&mut m.clean, i);
        }
    }
    b.build()
}

/// Each seed played once with the guard and once without.
fn executed(arms: &[Arm], assigned: &[bool]) -> CertificationModel<Mask> {
    let mut b = ModelBuilder::<Mask>::default();
    let mut sources: Vec<u64> = arms.iter().map(|a| a.source).collect();
    sources.sort_unstable();
    sources.dedup();
    b.sources(SupportBasis::InterventionBacked, &sources);
    let m = b.model_mut();
    for (i, a) in arms.iter().enumerate() {
        insert(&mut m.trial, i);
        if assigned[i] {
            insert(&mut m.assigned, i);
        }
        if a.held {
            insert(&mut m.outcome, i);
        }
    }
    b.build()
}

/// A fixed sequence, so that a run repeats.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn shuffle(&mut self, exposed: &mut [bool]) {
        for i in (1..exposed.len()).rev() {
            exposed.swap(i, self.below(i + 1));
        }
    }
}

/// The relation as an edge. Frequency is the outcome's rate among the exposed,
/// confidence n / (n + 1). The topology stays `Unknown`: no intermediate step
/// was recorded, and only a sealed chain may claim one.
fn edge(ids: (u8, u8, u8), mask: CausalMask, hits: u64, n: u64, c: Certification3) -> CausalEdge64 {
    let part = |x: f64| (x * 255.).round() as u8;
    let state = EpistemicState5::new(Epi5Gen::V1, Topology2::Unknown, c);
    let n_f = n as f64;
    CausalEdge64::pack_v2(
        ids.0,
        ids.1,
        ids.2,
        part(hits as f64 / n_f.max(1.)),
        part(n_f / (n_f + 1.)),
        mask,
        Orientation::default(),
        PlasticityState::ALL_FROZEN,
    )
    .with_inference_mantissa(InferenceType::Induction.to_mantissa())
    .with_epistemic_raw5(state.raw())
}

fn report(
    name: &str,
    ids: (u8, u8, u8),
    mask: CausalMask,
    exposed: &[bool],
    outcome: &[bool],
    certify: impl Fn(&[bool]) -> Certification3,
) {
    let count = |want: bool| {
        let of = exposed.iter().zip(outcome).filter(|(e, _)| **e == want);
        let (hits, n) = of.fold((0, 0), |(h, n), (_, o)| (h + u64::from(*o), n + 1));
        (hits, n)
    };
    let ((h1, n1), (h0, n0)) = (count(true), count(false));
    let earned = certify(exposed);
    let mut dice = Dice(7);
    let mut mixed = exposed.to_vec();
    let mut as_much = 0;
    for _ in 0..SHUFFLES {
        dice.shuffle(&mut mixed);
        as_much += u32::from(certify(&mixed).entails(earned));
    }
    let e = edge(ids, mask, h1, n1, earned);
    println!(
        "{name}: {h1}/{n1} exposed, {h0}/{n0} not; {earned:?}, by chance {:.1}%; edge {:#018x} raw5 {}",
        100. * f64::from(as_much) / f64::from(SHUFFLES),
        e.0,
        e.epistemic_raw5()
    );
}

fn main() {
    let path = std::env::args().nth(1).expect("the unit list");
    let (visits, arms) = read(&std::fs::read_to_string(path).expect("a readable file"));
    if !visits.is_empty() {
        let war: Vec<bool> = visits.iter().map(|v| v.war).collect();
        let relation = |name: &str, s: u8, exposed: Vec<bool>| {
            report(name, (s, 1, 1), CausalMask::SO, &exposed, &war, |x| {
                observed(&visits, x).observational_certification()
            });
        };
        let which = |f: fn(&Visit) -> bool| visits.iter().map(f).collect();
        relation("three or more soldiers -> war", 1, which(|v| v.force >= 3));
        relation("two or more soldiers -> war", 2, which(|v| v.force >= 2));
        relation(
            "an earlier war after a visit -> war",
            3,
            which(|v| v.history),
        );
        let sour = |v: &Visit| v.attitude == "annoyed" || v.attitude == "furious";
        relation("annoyed or furious -> war", 4, which(sour));
    }
    if !arms.is_empty() {
        let held: Vec<bool> = arms.iter().map(|a| a.held).collect();
        let guarded: Vec<bool> = arms.iter().map(|a| a.guarded).collect();
        let name = "guard -> city holds (staged crossing)";
        report(name, (5, 2, 2), CausalMask::PO, &guarded, &held, |x| {
            executed(&arms, x).certification()
        });
    }
}
