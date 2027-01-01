//! A save with a known answer: a city that falls to two Swordsmen, and could have been given
//! another defender in time.

use civcraft_agents::AGENTS;
use civcraft_sim::scenario::{HUMAN, UnitKind, fixtures::WorldBuilder};
use decision_finder::judge::kept;
use decision_finder::lane::Order;
use decision_finder::{Loss, Options, Watch, find, load};
use std::path::PathBuf;

const ROME: usize = 1;

/// `border-crossing` as Egypt declares war, with two Swordsmen where its Archers stand. From
/// here on the script is gone and Egypt plays by the rules of a computer nation.
fn save(label: &str) -> PathBuf {
    let scenario = civcraft_scenarios::find("border-crossing").unwrap();
    let (mut game, mut run) = scenario.start(civcraft_mapgen::generate(42));
    game.attach_agents(AGENTS).unwrap();
    assert!(game.set_agent_seat(ROME, AGENTS.by_name("sonata-passthrough").unwrap().id));
    game.configure_agent_profile(ROME, None).unwrap();
    for done in 0..7 {
        run.before_turn(&mut game, done);
        if done < 6 {
            game.simulate_turn();
        }
    }
    assert!(game.at_war(HUMAN, ROME));
    let archers = game.units_owned_by(HUMAN);
    let archers = archers.filter(|u| u.kind == UnitKind::Archer);
    let at: Vec<_> = archers.map(|u| (u.x, u.y)).collect();
    let mut world = WorldBuilder::new(&mut game);
    for at in at {
        world.unit(HUMAN, UnitKind::Swordsman, at);
    }
    world.random_seed(7);
    world.finish();
    let path = std::env::temp_dir().join(format!("finder-{label}-{}.save", std::process::id()));
    game.save_campaign(&path).unwrap();
    path
}

fn lost(label: &str, options: &Options) -> Vec<Loss> {
    let path = save(label);
    let (game, id) = load(&path, ROME, None).unwrap();
    std::fs::remove_file(path).unwrap();
    let mut heard = 0;
    let losses = find(game, (ROME, id), options, |_| heard += 1);
    assert_eq!(heard, losses.len());
    losses
}

const OPTIONS: Options = Options {
    turns: 4,
    back: 3,
    threads: 2,
    seed: 1,
    null: false,
};

#[test]
fn a_defender_helps_the_turn_before_and_not_when_the_city_falls() {
    let losses = lost("cause", &OPTIONS);
    let [loss] = &losses[..] else {
        panic!("one city falls, not {}", losses.len());
    };
    let [last, before, ..] = &loss.tried[..] else {
        panic!("more than one turn to go back");
    };
    assert_eq!((last.turn, before.turn), (loss.turn, loss.turn - 1));
    assert!(last.in_sight > 0);
    assert_eq!(loss.taken, Some((HUMAN, true)));

    // Too late: what is bought stands there only when the turn is over.
    assert_eq!(last.verdict.causes().count(), 0);
    assert_eq!(before.orders[0], Order::Hire);
    assert_eq!(before.verdict.causes().next(), Some(1));
    assert_eq!(before.verdict.edges[1].w_slot(), 1);
    let rate = |lane: usize| kept(&before.trials[lane].concat());
    assert!(rate(1) > 2 * rate(0), "{} against {}", rate(1), rate(0));

    // Another number of threads plays the same games.
    let again = lost(
        "again",
        &Options {
            threads: 3,
            ..OPTIONS
        },
    );
    assert_eq!(again[0].tried[1].trials, before.trials);
}

#[test]
fn a_rescue_is_played_on_with_the_same_dice_for_any_number_of_threads() {
    let path = save("aftermath");
    let (game, id) = load(&path, ROME, None).unwrap();
    std::fs::remove_file(path).unwrap();
    let case = |threads| {
        let options = Options { threads, ..OPTIONS };
        let mut watch = Watch::new(game.clone(), (ROME, id), options).unwrap();
        let mut cases =
            (0..OPTIONS.turns).flat_map(|_| watch.turn().into_iter().collect::<Vec<_>>());
        cases.next().expect("a city falls")
    };
    let (two, three) = (case(2), case(3));
    let turn = lost("aftermath-turn", &OPTIONS)[0].turn - 1;
    let play = |order| two.aftermath((turn, order), &[1, 5], 0..32);
    let (without, with) = (play(None), play(Some(Order::Hire)));
    assert_eq!(three.aftermath((turn, None), &[1, 5], 0..32), without);
    assert_eq!(two.aftermath((turn, None), &[1, 5], 8..16), without[8..16]);
    for at in 0..2 {
        let held =
            |games: &[Vec<decision_finder::Standing>]| games.iter().filter(|g| g[at].city).count();
        assert!(
            held(&with) > held(&without),
            "{} against {}",
            held(&with),
            held(&without)
        );
    }
}

#[test]
fn other_dice_alone_are_no_cause() {
    let options = Options {
        null: true,
        seed: 2,
        ..OPTIONS
    };
    let losses = lost("null", &options);
    let tried = &losses[0].tried;
    assert_eq!(tried.len(), OPTIONS.back);
    for turn in tried {
        assert_eq!(turn.orders.len(), 3);
        assert_ne!(turn.trials[1][0], turn.trials[0][0], "the same dice");
        assert_eq!(turn.verdict.causes().count(), 0);
    }
}

#[test]
fn a_seat_needs_a_player_whose_turns_can_be_repeated() {
    let path = save("players");
    let refused = |seat, player| load(&path, seat, player).err().unwrap();
    assert!(refused(HUMAN, None).contains("--as"));
    assert!(refused(ROME, Some("nobody")).contains("no player nobody"));
    assert!(refused(ROME, Some("scripted")).contains("cannot be given"));
    assert!(refused(99, Some("sonata-horizon")).contains("no seat 99"));
    assert!(load(&path, HUMAN, Some("sonata-director")).is_ok());
    std::fs::remove_file(path).unwrap();
}
