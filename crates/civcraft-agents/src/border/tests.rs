use super::evidence::Fact;
use super::*;

const SEAT: usize = 1;

fn track(unit: u32, sight: Sight) -> Track {
    Track {
        unit: UnitId::new(unit),
        at: (12, 10),
        moves: 1,
        seen: 8,
        sight,
    }
}

fn record(hostile: u16, quiet: u16) -> Record {
    Record {
        rival: 0,
        hostile: [hostile; 3],
        quiet: [quiet; 3],
        censored: 0,
    }
}

/// One unit in sight, no history, nothing imagined.
fn question() -> Question {
    let record = record(0, 0);
    Question {
        episode: 1,
        version: 1,
        turn: 10,
        rival: 0,
        city: CityId::new(1),
        opened: 8,
        due: 13,
        units: vec![track(1, Sight::InSight)],
        record,
        chances: record.chances(),
        attitude: None,
        defenders: 1,
        guarded: false,
        last_safe: None,
        options: vec![Stance::Follow, Stance::Guard],
        imagined: None,
        effect: None,
    }
}

fn with_record(mut q: Question, record: Record) -> Question {
    q.record = record;
    q.chances = record.chances();
    q
}

fn imagined(follow_holds: bool) -> Option<Imagined> {
    Some(Imagined {
        follow_holds,
        guard_holds: true,
        turns: 2,
        games: 2,
    })
}

#[test]
fn horizon_decides_from_the_chance_the_danger_and_the_fog() {
    let falls = Question {
        imagined: imagined(false),
        ..question()
    };
    let holds = Question {
        imagined: imagined(true),
        ..question()
    };
    let mut lost = falls.clone();
    lost.units = vec![track(1, Sight::Unseen)];
    let lost = with_record(lost, record(0, 2));
    let mut lost_offered = lost.clone();
    lost_offered.options.push(Stance::Scout);
    let long_quiet = with_record(lost_offered.clone(), record(0, 7));
    let betrayed = with_record(falls.clone(), record(1, 2));
    assert_eq!(lost.chances[TACTICAL], 16);
    assert_eq!(long_quiet.chances[TACTICAL], 9);
    assert_eq!(betrayed.chances[TACTICAL], 28);
    let table = [
        ("no history, city falls", falls, Stance::Guard),
        ("no history, city holds", holds, Stance::Follow),
        ("nothing imagined", question(), Stance::Guard),
        ("two quiet, lost, no scout", lost, Stance::Follow),
        ("two quiet, lost, scout", lost_offered, Stance::Scout),
        ("seven quiet, lost", long_quiet, Stance::Follow),
        ("hostile after two quiet", betrayed, Stance::Guard),
    ];
    for (name, q, stance) in table {
        assert_eq!(Horizon.decide(&q).reply, Reply::Choose(stance), "{name}");
    }
}

fn sighting(unit: u32) -> Fact {
    Fact::Seen {
        unit: UnitId::new(unit),
        owner: 0,
        city: CityId::new(1),
        home: (10, 10),
        at: (12, 10),
        moves: 1,
    }
}

fn tell(log: &mut Log, beliefs: &mut Beliefs, turn: u32, facts: Vec<Fact>) {
    let wake = log.publish(turn, facts).expect("facts to publish");
    beliefs.wake(log, wake, turn);
}

#[test]
fn a_proposal_is_admitted_only_for_its_version_turn_and_open_question() {
    let (mut log, mut beliefs) = (Log::new(1), Beliefs::new(1));
    tell(&mut log, &mut beliefs, 3, vec![sighting(1)]);
    let options = [Stance::Follow, Stance::Guard];
    let proposal = Proposal {
        episode: beliefs.episodes[0].id,
        version: beliefs.consumed(),
        turn: 3,
        stance: Stance::Guard,
    };
    assert_eq!(proposal.admit(&beliefs, 3, &options), Ok(Stance::Guard));
    assert_eq!(proposal.admit(&beliefs, 4, &options), Err(Refusal::Late));
    let scout = Proposal {
        stance: Stance::Scout,
        ..proposal
    };
    assert_eq!(
        scout.admit(&beliefs, 3, &options),
        Err(Refusal::NotAnOption)
    );

    let war = Fact::WarOnUs {
        by: 0,
        forced: false,
    };
    tell(&mut log, &mut beliefs, 4, vec![war]);
    assert_eq!(
        proposal.admit(&beliefs, 3, &options),
        Err(Refusal::Outdated)
    );
    let after = Proposal {
        version: beliefs.consumed(),
        turn: 4,
        ..proposal
    };
    assert_eq!(after.admit(&beliefs, 4, &options), Err(Refusal::Closed));
}

/// Notes with something in every part that can be filled from outside.
fn full_notes() -> Notes {
    let mut notes = Notes::new(SEAT);
    tell(&mut notes.log, &mut notes.beliefs, 3, vec![sighting(1)]);
    notes.orders = Orders {
        guard: Some((10, 10)),
        scout: Some(UnitId::new(9)),
    };
    notes.pending = vec![(1, 1)];
    notes
}

#[test]
fn notes_and_sonatas_bytes_come_apart_as_they_were_joined() {
    let notes = full_notes();
    let slot = notes.clone().join(b"sonata bytes");
    assert!(slot.starts_with(&MAGIC));
    let (ours, sonata) = Notes::split(&slot, SEAT);
    assert_eq!(ours, notes);
    assert_eq!(sonata, b"sonata bytes");
}

#[test]
fn a_slot_without_our_mark_is_all_sonatas() {
    let bytes = b"\x0dsonata only".to_vec();
    let (notes, sonata) = Notes::split(&bytes, SEAT);
    assert_eq!(notes, Notes::new(SEAT));
    assert_eq!(sonata, bytes);
}

#[test]
fn truncated_notes_are_not_read() {
    let slot = full_notes().join(&[]);
    // Cut inside the mark's length, and inside the notes.
    for end in [6, 12, slot.len() - 1] {
        let (notes, sonata) = Notes::split(&slot[..end], SEAT);
        assert_eq!(notes, Notes::new(SEAT), "cut at {end}");
        assert_eq!(sonata, &slot[..end], "cut at {end}");
    }
}

#[test]
fn sonatas_notes_win_when_both_do_not_fit() {
    let big = vec![7; MAX_MEMORY_BYTES - 40];
    assert_eq!(full_notes().join(&big), big);
}

/// A record file holding one exchange. `Recorded` wants a lasting string.
fn file(version: u32, prompt: &str, reply: Option<&str>) -> Recorded {
    let reply = reply.map_or(String::new(), |r| format!("reply = \"{r}\"\n"));
    let text = format!(
        "provenance = \"authored\"\nprovider = \"none\"\nmodel = \"hand\"\n\
         settings = \"-\"\nprompt_version = {version}\n\
         [[exchange]]\nprompt = '''\n{prompt}'''\n{reply}"
    );
    Recorded(Box::leak(text.into_boxed_str()))
}

#[test]
fn a_recorded_reply_answers_only_its_own_prompt() {
    let q = question();
    let asked = prompt_text(&q);
    let now = recorded::PROMPT_VERSION;

    let answer = file(now, &asked, Some("guard")).decide(&q);
    assert_eq!(answer.reply, Reply::Choose(Stance::Guard));
    assert_eq!(answer.reason, "recorded_reply");
    assert!(answer.steps.starts_with("authored:"), "{}", answer.steps);

    let other = file(now, "another prompt", Some("guard")).decide(&q);
    assert_eq!(
        (other.reply, other.reason),
        (Reply::Unavailable, "no_recorded_reply")
    );
    let outstanding = file(now, &asked, None).decide(&q);
    assert_eq!(outstanding.reply, Reply::Later);
    let attack = file(now, &asked, Some("attack")).decide(&q);
    assert_eq!(
        (attack.reply, attack.reason),
        (Reply::Unavailable, "reply_not_an_option")
    );
    let old = file(now + 1, &asked, Some("guard")).decide(&q);
    assert_eq!(
        (old.reply, old.reason),
        (Reply::Unavailable, "other_prompt_version")
    );
}

#[test]
fn a_prompt_counts_the_units_it_does_not_name() {
    let mut q = question();
    q.units = (1..=6).map(|unit| track(unit, Sight::InSight)).collect();
    let text = prompt_text(&q);
    assert!(text.contains("Units not listed: 2"), "{text}");
    assert_eq!(text.matches("[in sight]").count(), 4, "{text}");
}

#[test]
fn a_prompt_never_says_that_an_unseen_unit_left() {
    let mut q = question();
    q.units = vec![track(1, Sight::Unseen)];
    let text = prompt_text(&q);
    assert!(text.contains("whereabouts unknown"), "{text}");
    for word in ["left", "gone", "went", "home", "away"] {
        assert!(!text.contains(word), "{word}: {text}");
    }
}

#[test]
fn a_departure_we_saw_never_brings_the_guard_back() {
    let mut q = question();
    q.units = vec![track(1, Sight::Away), track(2, Sight::Away)];
    for answer in [Horizon.decide(&q), Weigh.decide(&q)] {
        assert_eq!(answer.reply, Reply::Choose(Stance::Follow));
        assert_eq!(answer.reason, "seen_elsewhere");
    }
    // One of them still missing is another matter.
    q.units[1].sight = Sight::Unseen;
    assert_eq!(Horizon.decide(&q).reply, Reply::Choose(Stance::Guard));
}

#[test]
fn weigh_asks_what_a_guard_changes_and_looks_when_it_cannot_tell() {
    let effect = |follow, guard, spare| {
        Some(Effect {
            follow,
            guard,
            low: 0.,
            high: guard - follow,
            worth: 100.,
            spare,
        })
    };
    let ask = |units: u32, effect| {
        let mut q = question();
        q.units = (1..=units).map(|u| track(u, Sight::InSight)).collect();
        q.effect = effect;
        let answer = Weigh.decide(&q);
        (answer.reply, answer.reason)
    };
    let (guard, follow) = (Reply::Choose(Stance::Guard), Reply::Choose(Stance::Follow));
    assert_eq!(ask(3, effect(0.2, 0.8, true)), (guard, "worth_its_cost"));
    // The same danger, where a guard cannot help or has to be trained first.
    let useless = (follow, "guard_changes_nothing");
    assert_eq!(ask(3, effect(0.2, 0.2, true)), useless);
    let dear = (follow, "not_worth_its_cost");
    assert_eq!(ask(3, effect(0.2, 0.8, false)), dear);
    // Fewer soldiers, less likely war.
    assert_eq!(ask(1, effect(0.2, 0.3, true)), dear);
    assert_eq!(ask(3, None), (follow, "effect_unknown_no_scout"));
    let mut q = question();
    q.options.push(Stance::Scout);
    assert_eq!(Weigh.decide(&q).reply, Reply::Choose(Stance::Scout));
}
