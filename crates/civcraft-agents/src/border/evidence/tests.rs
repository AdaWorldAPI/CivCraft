use super::*;

const HOME: Tile = (10, 10);

/// A soldier of `owner` in sight near `city`.
fn near(city: u32, unit: u32, owner: u8, at: Tile) -> Fact {
    Fact::Seen {
        unit: UnitId::new(unit),
        owner,
        city: CityId::new(city),
        home: HOME,
        at,
        moves: 1,
    }
}

fn seen(unit: u32, owner: u8, at: Tile) -> Fact {
    near(1, unit, owner, at)
}

fn lost(unit: u32) -> Fact {
    Fact::OutOfSight {
        unit: UnitId::new(unit),
    }
}

fn published(log: &mut Log, turn: u32, facts: Vec<Fact>) -> Wake {
    log.publish(turn, facts).expect("facts to publish")
}

/// Publishes one version and wakes `beliefs` on the same turn.
fn tell(log: &mut Log, beliefs: &mut Beliefs, turn: u32, facts: Vec<Fact>) -> Consumed {
    let wake = published(log, turn, facts);
    beliefs.wake(log, wake, turn)
}

#[test]
fn duplicate_late_and_foreign_wakes_change_nothing() {
    let (mut log, mut b) = (Log::new(0), Beliefs::new(0));
    let first = published(&mut log, 1, vec![seen(1, 1, (12, 10))]);
    b.wake(&log, first, 1);
    let second = published(&mut log, 2, vec![lost(1)]);
    b.wake(&log, second, 2);
    let before = b.clone();
    assert_eq!(b.wake(&log, second, 2).versions, 0);
    assert_eq!(b, before);
    assert_eq!(b.wake(&log, first, 2).versions, 0);
    assert_eq!(b, before);
    // There is something new to read, but the notice is for another seat.
    let third = published(&mut log, 3, vec![seen(2, 1, (13, 10))]);
    let foreign = Wake { seat: 1, ..third };
    assert_eq!(b.wake(&log, foreign, 3), Consumed::default());
    assert_eq!(b, before);
    b.wake(&log, third, 3);
    assert_ne!(b, before);
}

#[test]
fn lost_and_reordered_wakes_end_in_the_same_state() {
    let mut log = Log::new(0);
    let mut every = Beliefs::new(0);
    let versions = [
        vec![seen(1, 1, (13, 10))],
        vec![seen(1, 1, (12, 10)), near(2, 2, 1, (8, 10))],
        vec![lost(1)],
    ];
    let mut wakes = Vec::new();
    for (turn, facts) in (1..).zip(versions) {
        let wake = published(&mut log, turn, facts);
        every.wake(&log, wake, turn);
        wakes.push(wake);
    }
    let mut once = Beliefs::new(0);
    once.wake(&log, wakes[2], 3);
    let mut shuffled = Beliefs::new(0);
    for i in [2, 0, 1] {
        shuffled.wake(&log, wakes[i], 3);
    }
    assert_eq!((every.episodes.len(), every.forecasts.len()), (2, 6));
    for other in [&once, &shuffled] {
        assert_eq!(other.episodes, every.episodes);
        assert_eq!(other.records, every.records);
        assert_eq!(other.forecasts, every.forecasts);
        assert_eq!(other.consumed(), every.consumed());
    }
}

#[test]
fn a_gap_is_named_and_followed_units_become_unseen() {
    let (mut log, mut b) = (Log::new(0), Beliefs::new(0));
    tell(&mut log, &mut b, 1, vec![seen(1, 1, (12, 10))]);
    let mut kept_up = b.clone();
    let mut last = None;
    for _ in 0..MAX_VERSIONS + 2 {
        // A fact that touches no episode.
        let wake = published(&mut log, 2, vec![Fact::OurWar { on: 7 }]);
        kept_up.wake(&log, wake, 2);
        last = Some(wake);
    }
    let done = b.wake(&log, last.unwrap(), 2);
    let to = log.head() - MAX_VERSIONS as u32;
    assert_eq!(done.gap, Some(Gap { from: 2, to }));
    assert_eq!(done.versions, MAX_VERSIONS as u32);
    assert_eq!(b.episodes[0].units[0].sight, Sight::Unseen);
    assert!(!b.episodes[0].all_away());
    // Without the gap the same unit is still in sight.
    assert_eq!(kept_up.episodes[0].units[0].sight, Sight::InSight);
}

#[test]
fn fog_is_not_departure() {
    let (mut log, mut b) = (Log::new(0), Beliefs::new(0));
    tell(&mut log, &mut b, 1, vec![seen(1, 1, (12, 10))]);
    b.episodes[0].guarded = true;
    tell(&mut log, &mut b, 2, vec![lost(1)]);
    let e = &b.episodes[0];
    assert!(e.open() && e.unseen() && e.guarded);
    assert!(!e.all_away());
    let away = Fact::Away {
        unit: UnitId::new(1),
    };
    tell(&mut log, &mut b, 3, vec![away]);
    let e = &b.episodes[0];
    assert!(e.all_away() && !e.unseen());
    assert!(!e.guarded);
}

#[test]
fn one_visit_is_one_piece_of_evidence() {
    let (mut log, mut b) = (Log::new(0), Beliefs::new(0));
    for turn in 1..=4 {
        let at = (15 - turn as i32, 10);
        tell(&mut log, &mut b, turn, vec![seen(1, 1, at)]);
    }
    assert_eq!(b.episodes.len(), 1);
    // Three were issued, one per lead; the 2-turn one came due on turn 4.
    let leads: Vec<u8> = b.forecasts.iter().map(|f| f.lead).collect();
    assert_eq!(leads, [1, 2]);
    assert_eq!(b.record(1).quiet, [1, 0, 0]);
    let first = b.episodes[0].id;
    // Past the tactical due turn, with the unit still parked in sight.
    let due = b.episodes[0].due;
    tell(&mut log, &mut b, due + 1, vec![seen(1, 1, (11, 11))]);
    assert_eq!(b.record(1).quiet, [1, 1, 0]);
    assert_eq!(b.record(1).quiet[TACTICAL], 1);
    tell(&mut log, &mut b, due + 2, vec![seen(1, 1, (11, 10))]);
    assert_eq!(b.episodes.len(), 1);
    assert_eq!(b.episodes[0].id, first);
    assert_eq!(b.forecasts.len(), 1);
    assert_eq!(b.record(1).quiet[TACTICAL], 1);
    tell(&mut log, &mut b, due + 3, vec![lost(1)]);
    assert!(b.episodes.is_empty());
    tell(&mut log, &mut b, due + 4, vec![seen(1, 1, (12, 10))]);
    assert_eq!(b.episodes.len(), 1);
    assert_ne!(b.episodes[0].id, first);
    assert!(b.episodes[0].open());
    assert_eq!(b.forecasts.len(), 4);
}

/// The rival's record after a visit on turn 1 and `fact` on `turn`.
fn record_after(turn: u32, fact: Fact) -> Record {
    let (mut log, mut b) = (Log::new(0), Beliefs::new(0));
    tell(&mut log, &mut b, 1, vec![seen(1, 1, (12, 10))]);
    tell(&mut log, &mut b, turn, vec![fact]);
    b.record(1)
}

#[test]
fn war_scores_only_the_forecasts_it_arrived_in_time_for() {
    let war = Fact::WarOnUs {
        by: 1,
        forced: false,
    };
    let early = record_after(3, war);
    assert_eq!((early.hostile, early.quiet), ([1, 1, 1], [0, 0, 0]));
    // Turn 7 is after the first two due turns (3 and 6), before the last.
    let late = record_after(7, war);
    assert_eq!((late.hostile, late.quiet), ([0, 0, 1], [1, 1, 0]));
    let forced = Fact::WarOnUs {
        by: 1,
        forced: true,
    };
    for fact in [forced, Fact::OurWar { on: 1 }] {
        let r = record_after(3, fact);
        assert_eq!((r.hostile, r.quiet, r.censored), ([0; 3], [0; 3], 3));
    }
}

#[test]
fn no_sample_is_not_zero_and_chances_never_fall_with_the_lead() {
    let none = Record::default();
    assert_eq!(none.truth(TACTICAL), None);
    assert_eq!(none.chances(), [25, 25, 25]);
    let quiet = Record {
        quiet: [0, 1, 0],
        ..none
    };
    assert_eq!(quiet.truth(TACTICAL), Some((0.0, 0.5)));
    let cases = [
        ([3, 0, 0], [0, 0, 0]),
        ([3, 3, 0], [0, 0, 30]),
        ([0, 0, 0], [0, 9, 9]),
        ([1, 2, 9], [8, 3, 0]),
    ];
    for (hostile, quiet) in cases {
        let r = Record {
            hostile,
            quiet,
            ..none
        };
        let c = r.chances();
        assert!(c[0] <= c[1] && c[1] <= c[2], "{r:?} gave {c:?}");
    }
}

#[test]
fn a_resolution_reopens_only_the_same_rivals_questions() {
    let (mut log, mut b) = (Log::new(0), Beliefs::new(0));
    tell(&mut log, &mut b, 1, vec![near(1, 1, 1, (12, 10))]);
    let facts = vec![near(2, 2, 1, (8, 10)), near(3, 3, 2, (10, 12))];
    let wake = published(&mut log, 3, facts);
    b.wake(&log, wake, 3);
    assert_eq!(b.episodes.len(), 3);
    for e in &mut b.episodes {
        e.ask = false;
    }
    // Only the first visit is past its tactical due turn.
    b.wake(&log, wake, b.episodes[0].due + 1);
    let open: Vec<bool> = b.episodes.iter().map(Episode::open).collect();
    assert_eq!(open, [false, true, true]);
    let ask: Vec<bool> = b.episodes.iter().map(|e| e.ask).collect();
    assert_eq!(ask, [false, true, false]);
}

#[test]
fn saved_copies_continue_like_the_originals() {
    let (mut log, mut b) = (Log::new(0), Beliefs::new(0));
    tell(&mut log, &mut b, 1, vec![seen(1, 1, (13, 10))]);
    // One version is still unread when the game is saved.
    published(&mut log, 2, vec![seen(1, 1, (12, 10))]);
    let saved = bincode::serialize(&(&log, &b)).unwrap();
    let (mut log2, mut b2): (Log, Beliefs) = bincode::deserialize(&saved).unwrap();
    assert_eq!((&log2, &b2), (&log, &b));
    let before = b.clone();
    for (turn, fact) in [(3, lost(1)), (7, seen(2, 1, (11, 10)))] {
        tell(&mut log, &mut b, turn, vec![fact]);
        tell(&mut log2, &mut b2, turn, vec![fact]);
    }
    assert_eq!((&log2, &b2), (&log, &b));
    assert_ne!(b, before);
}

#[test]
fn a_reader_that_wakes_late_settles_each_turn_in_its_place() {
    let fact = |unit, at| seen(unit, 3, at);
    let versions = [
        (1, vec![fact(5, (12, 10))]),
        (
            2,
            vec![Fact::OutOfSight {
                unit: UnitId::new(5),
            }],
        ),
        (
            7,
            vec![Fact::Away {
                unit: UnitId::new(99),
            }],
        ),
        (8, vec![fact(5, (12, 10))]),
    ];
    let mut log = Log::new(1);
    let (mut prompt, mut late) = (Beliefs::new(1), Beliefs::new(1));
    let mut last = None;
    for (turn, facts) in versions {
        let wake = log.publish(turn, facts).unwrap();
        prompt.wake(&log, wake, turn);
        last = Some(wake);
    }
    late.wake(&log, last.unwrap(), 8);
    assert_eq!(late.episodes, prompt.episodes);
    assert_eq!(late.records, prompt.records);
    assert_eq!(late.episodes[0].opened, 8);
}

#[test]
fn a_war_declared_in_a_gap_is_never_scored_as_quiet() {
    let mut log = Log::new(1);
    let mut beliefs = Beliefs::new(1);
    let wake = log.publish(1, vec![seen(5, 3, (12, 10))]).unwrap();
    beliefs.wake(&log, wake, 1);
    beliefs.episodes[0].guarded = true;
    log.publish(
        2,
        vec![Fact::WarOnUs {
            by: 3,
            forced: false,
        }],
    );
    for _ in 0..MAX_VERSIONS {
        let unit = UnitId::new(99);
        log.publish(3, vec![Fact::Away { unit }]);
    }
    let wake = Wake {
        seat: 1,
        version: log.head(),
    };
    assert!(beliefs.wake(&log, wake, 3).gap.is_some());
    assert!(beliefs.episodes[0].guarded, "not knowing is no stand-down");
    beliefs.wake(&log, wake, 40);
    let record = beliefs.record(3);
    assert_eq!(
        (record.quiet, record.hostile, record.censored),
        ([0; 3], [0; 3], 3)
    );
    assert!(beliefs.episodes.is_empty());
}

/// A crowded turn takes several versions. Nothing seen is dropped.
#[test]
fn a_crowded_turn_is_published_whole() {
    let mut log = Log::new(1);
    let mut beliefs = Beliefs::new(1);
    let crowd = 2 * MAX_FACTS as u32 + 1;
    let first = (0..crowd).map(|unit| seen(unit, 3, (12, 10))).collect();
    let wake = log.publish(1, first).unwrap();
    assert_eq!((wake.version, log.head()), (3, 3));
    beliefs.wake(&log, wake, 1);
    assert_eq!(beliefs.episodes[0].units.len(), crowd as usize);
    // The last fact is the departure of a unit we follow.
    let mut second: Vec<Fact> = (crowd..2 * crowd)
        .map(|unit| seen(unit, 3, (13, 10)))
        .collect();
    second.push(Fact::Away {
        unit: UnitId::new(0),
    });
    let wake = log.publish(2, second).unwrap();
    beliefs.wake(&log, wake, 2);
    assert_eq!(beliefs.episodes[0].units[0].sight, Sight::Away);
}
