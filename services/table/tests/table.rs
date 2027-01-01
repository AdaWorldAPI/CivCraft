//! A table as its pages use it: only keys, bytes in and bytes out.

use civcraft_sim::agent_api::{Pact, TilePos, UnitKind};
use civcraft_sim::scenario::fixtures::WorldBuilder;
use civcraft_table::table::Table;
use civcraft_table::wire::{self, Act};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(60);

fn open() -> Table {
    Table::open(7, PATIENCE, None).unwrap()
}

fn join(table: &mut Table, seat: usize, name: &str, now: Instant) {
    let key = table.seats[seat].key;
    assert_eq!(table.seat_of(&key, now), Some(seat));
    table.act(seat, Act::Join(name.into())).unwrap();
}

/// The settler of a seat and where it stands, as the game knows it.
fn settler(table: &Table, seat: usize) -> u32 {
    let units = table.game.units_owned_by(seat);
    let mut settlers = units.filter(|u| u.kind.stats().can_found);
    settlers.next().expect("everyone begins with one").id.get()
}

fn found(table: &mut Table, seat: usize) {
    let unit = settler(table, seat);
    let order = wire::FOUND;
    table.act(seat, Act::Unit { unit, order }).unwrap();
}

#[test]
fn two_people_play_at_the_same_time_and_computers_in_the_other_seats() {
    let mut table = open();
    let now = Instant::now();
    assert_eq!(table.seats.len(), 4);
    join(&mut table, 0, "Ann", now);
    join(&mut table, 2, "Ben", now);
    let names = [0, 1, 2, 3].map(|s| table.game.seat_agent_name(s).unwrap());
    assert_eq!(
        names,
        ["person", "sonata-director", "person", "sonata-director"]
    );

    // Both found a city in the first turn, without waiting for each other.
    found(&mut table, 2);
    found(&mut table, 0);
    for seat in [0, 2] {
        assert_eq!(table.game.cities_owned_by(seat).count(), 1);
    }
    let turn = table.game.turn();
    table.act(0, Act::Ready(true)).unwrap();
    table.tick(now);
    assert_eq!(table.game.turn(), turn, "Ben is still thinking");
    table.act(2, Act::Ready(true)).unwrap();
    table.tick(now);
    assert_eq!(table.game.turn(), turn + 1);
    assert!(table.seats.iter().all(|s| !s.ready));
    // The computers have played as well.
    assert!(table.game.cities_owned_by(1).count() + table.game.cities_owned_by(3).count() > 0);
}

#[test]
fn nobody_waits_for_ever_and_an_empty_table_stands_still() {
    let mut table = open();
    let now = Instant::now();
    join(&mut table, 0, "Ann", now);
    join(&mut table, 1, "Ben", now);
    let turn = table.game.turn();
    table.act(0, Act::Ready(true)).unwrap();
    table.tick(now);
    let keys = [table.seats[0].key, table.seats[1].key];
    let later = now + PATIENCE;
    for key in keys {
        table.seat_of(&key, later);
    }
    table.tick(later - Duration::from_secs(1));
    assert_eq!(table.game.turn(), turn);
    table.tick(later);
    assert_eq!(table.game.turn(), turn + 1, "Ben took too long");

    // Ben leaves the page. Ann need not wait for him.
    let gone = later + Duration::from_secs(100);
    table.seat_of(&keys[0], gone);
    table.act(0, Act::Ready(true)).unwrap();
    table.tick(gone);
    assert_eq!(table.game.turn(), turn + 2);
    // Now nobody is there, though Ann was ready.
    table.act(0, Act::Ready(true)).unwrap();
    table.tick(gone + Duration::from_secs(1_000));
    assert_eq!(table.game.turn(), turn + 2);
}

#[test]
fn a_seat_can_do_nothing_with_what_belongs_to_another() {
    let mut table = open();
    let now = Instant::now();
    join(&mut table, 0, "Ann", now);
    join(&mut table, 1, "Ben", now);
    let theirs = settler(&table, 1);
    let order = wire::FOUND;
    assert!(
        table
            .act(
                0,
                Act::Unit {
                    unit: theirs,
                    order
                }
            )
            .is_err()
    );
    assert!(
        table
            .act(
                0,
                Act::Go {
                    unit: theirs,
                    x: 3,
                    y: 3
                }
            )
            .is_err()
    );
    assert_eq!(table.game.cities_owned_by(1).count(), 0);
    // Only the host gives other people's seats away, and only who sits down plays.
    assert!(table.act(1, Act::Leave(0)).is_err());
    assert!(table.act(2, Act::Ready(true)).is_err());
    assert_eq!(table.seat_of(&[0; 16], now), None);
    table.act(0, Act::Leave(1)).unwrap();
    assert_eq!(table.game.seat_agent_name(1), Some("sonata-director"));
}

#[test]
fn a_page_is_told_nothing_that_its_seat_does_not_know() {
    let mut table = open();
    let now = Instant::now();
    join(&mut table, 0, "Ann", now);
    join(&mut table, 1, "Ben", now);
    found(&mut table, 1);
    let town = table.game.cities_owned_by(1).next().unwrap().name.clone();
    let contains = |state: &[u8], what: &[u8]| state.windows(what.len()).any(|w| w == what);

    let ben = wire::state(&mut table, 1, now);
    assert!(contains(&ben, town.as_bytes()));
    let ann = wire::state(&mut table, 0, now);
    assert!(!contains(&ann, town.as_bytes()), "Ann has not seen {town}");
    assert!(!contains(&ann, table.nation(1).as_bytes()), "nor met Ben");
    // Whoever sits down sees at once, and not only after the first round.
    for seat in [0, 1] {
        let in_sight = table.game.seat_session(seat, |turn| {
            let view = turn.view();
            view.known_tiles().filter(|(_, _, t)| t.visible).count()
        });
        assert!(in_sight.unwrap() > 5, "{in_sight:?}");
    }
    // The links of the others are for the host alone.
    let (host, other) = (table.seats[0].key, table.seats[2].key);
    assert!(contains(&ann, &other) && !contains(&ben, &other));
    assert!(!contains(&ben, &host));
    // Who has not sat down yet learns who is there, and nothing of the game.
    let outside = wire::state(&mut table, 2, now);
    assert!(
        contains(&outside, b"Ben") && outside.len() < 200,
        "{}",
        outside.len()
    );
}

#[test]
fn two_people_fight_and_make_peace_only_when_both_want_it() {
    let mut table = open();
    let now = Instant::now();
    join(&mut table, 0, "Ann", now);
    join(&mut table, 1, "Ben", now);
    let at = table
        .game
        .units_owned_by(0)
        .next()
        .map(|u| (u.x, u.y))
        .unwrap();
    let east = civcraft_sim::agent_api::staggered_ring(TilePos::new(at.0, at.1), 1);
    let land = |t: &TilePos| {
        let tile = table.game.tile(t.x, t.y);
        !tile.terrain.is_water() && !table.game.units().iter().any(|u| (u.x, u.y) == (t.x, t.y))
    };
    let beside = east
        .into_iter()
        .find(land)
        .expect("land beside the settlers");
    let mut world = WorldBuilder::new(&mut table.game);
    world.diplomacy(0, 1, Pact::Peace, 1, [0, 0]);
    world.unit(1, UnitKind::Warrior, (beside.x, beside.y));
    for _ in 0..3 {
        world.unit(0, UnitKind::ModernArmor, at);
    }
    world.finish();
    let tank = |table: &Table| {
        let mut own = table.game.units_owned_by(0);
        own.find(|u| u.kind == UnitKind::ModernArmor)
            .unwrap()
            .id
            .get()
    };
    let (unit, x, y) = (tank(&table), beside.x as u16, beside.y as u16);
    let pact = |table: &mut Table| {
        let seen = table.game.seat_session(0, |turn| turn.view().relations());
        seen.unwrap().iter().find(|r| r.rival == 1).unwrap().pact
    };
    let refused = table.act(0, Act::Go { unit, x, y }).unwrap_err();
    assert!(refused.contains("at peace"), "{refused}");
    table.act(0, Act::War(1)).unwrap();
    assert_eq!(pact(&mut table), Pact::War);
    table.act(0, Act::Go { unit, x, y }).unwrap();
    let won = &table.seats[0].news.back().unwrap().1;
    assert!(won.contains("has won"), "{won}");

    table.act(0, Act::Peace(1)).unwrap();
    assert_eq!(pact(&mut table), Pact::War, "Ben has not agreed");
    table.act(1, Act::Peace(0)).unwrap();
    assert_eq!(pact(&mut table), Pact::Peace);
    // The wish is used up: a new war is not ended by the old one.
    table.act(1, Act::War(0)).unwrap();
    table.act(1, Act::Peace(0)).unwrap();
    assert_eq!(pact(&mut table), Pact::War);
}

#[test]
fn a_saved_table_goes_on_with_the_same_seats() {
    let folder = std::env::temp_dir().join(format!("table-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let save = folder.join("game.save");
    let now = Instant::now();
    let mut table = Table::open(7, PATIENCE, Some(save.clone())).unwrap();
    join(&mut table, 1, "Ben", now);
    found(&mut table, 1);
    table.act(1, Act::Ready(true)).unwrap();
    table.tick(now);
    let (key, turn) = (table.seats[1].key, table.game.turn());
    drop(table);

    let mut again = Table::open(8, PATIENCE, Some(save.clone())).unwrap();
    assert_eq!(again.game.turn(), turn);
    assert_eq!(again.seat_of(&key, now), Some(1));
    assert_eq!(
        (again.seats[1].name.as_str(), again.seats[1].taken),
        ("Ben", true)
    );
    assert_eq!(again.game.seat_agent_name(1), Some("person"));
    assert_eq!(again.game.cities_owned_by(1).count(), 1);
    // A broken save is reported and left alone.
    std::fs::write(&save, b"not a game").unwrap();
    assert!(Table::open(9, PATIENCE, Some(save.clone())).is_err());
    assert_eq!(std::fs::read(&save).unwrap(), b"not a game");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn every_sheet_of_the_page_is_there() {
    use civcraft_table::art;
    let page = include_str!("../src/land.js");
    let list = page
        .split("const SHEETS = [")
        .nth(1)
        .unwrap()
        .split("];")
        .next()
        .unwrap();
    let ground = page
        .split("const LAND = [")
        .nth(1)
        .unwrap()
        .split("];")
        .next()
        .unwrap();
    let names = [list, ground].map(|l| l.split('"').skip(1).step_by(2));
    let names: Vec<&str> = names.into_iter().flatten().collect();
    assert_eq!(names.len(), 32);
    for name in names.into_iter().chain([
        "cities",
        "parchment",
        "freeciv/units",
        "resources",
        "icons",
        "leaders",
    ]) {
        let sheet = art::sheet(&format!("/art/{name}.webp"));
        assert_eq!(&sheet.expect(name)[8..12], b"WEBP");
    }
    // And the sheet of every unit of our own.
    for line in include_str!("../art/figures.txt").lines() {
        let sheet = line.split('\t').nth(1).unwrap();
        assert!(art::sheet(&format!("/art/units-{sheet}.webp")).is_some());
    }
    assert!(art::sheet("/art/../Cargo.webp").is_none());
}

#[test]
fn the_book_has_a_page_for_everything_and_leads_from_one_to_the_next() {
    use civcraft_table::book::book;
    let lines: Vec<Vec<&str>> = book().lines().map(|l| l.split('\t').collect()).collect();
    let of = |kind: &'static str| lines.iter().filter(move |l| l[0] == kind);
    let fields = [
        ("t", 7, 83),
        ("u", 7, 92),
        ("b", 9, 83),
        ("g", 4, 8),
        ("r", 3, 26),
    ];
    for (kind, width, count) in fields {
        assert_eq!(of(kind).count(), count, "{kind}");
        assert!(of(kind).all(|l| l.len() == width), "{kind}");
    }
    let known = |tech: &str| tech.is_empty() || of("t").any(|t| t[1] == tech);
    assert!(of("t").flat_map(|t| t[5].split(',')).all(known));
    assert!(
        of("u")
            .chain(of("b"))
            .chain(of("r"))
            .chain(of("g"))
            .all(|l| known(l[2]))
    );
    for b in of("b").chain(of("g")) {
        assert!(!b.last().unwrap().is_empty(), "nothing is said about {b:?}");
    }
    let temple = of("b").find(|b| b.last().unwrap().contains("one unhappy citizen"));
    assert!(temple.is_some());
}

/// `UPDATE_PAGES=1 cargo test` writes it anew.
#[test]
fn the_page_of_the_advances_is_up_to_date() {
    let page = civcraft_table::book::advances_page();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/ADVANCES.md");
    if std::env::var_os("UPDATE_PAGES").is_some() {
        std::fs::write(path, &page).unwrap();
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    assert!(kept == page, "docs/ADVANCES.md is old: UPDATE_PAGES=1");
}

#[test]
fn every_unit_has_its_picture() {
    let pictures = include_str!("../art/freeciv/units.txt").lines();
    let pictures: Vec<&str> = pictures.filter_map(|l| l.split('\t').next()).collect();
    let names = civcraft_table::wire::names();
    let units = names.lines().filter_map(|l| l.strip_prefix("u\t"));
    let units: Vec<&str> = units.filter_map(|l| l.split('\t').next()).collect();
    assert_eq!(pictures, units);
    let own = include_str!("../art/figures.txt");
    let placed = names.lines().filter(|l| l.starts_with("f\t")).count();
    assert_eq!(
        placed,
        own.lines().count(),
        "a figure of a unit there is not"
    );
}

#[test]
fn every_portrait_belongs_to_a_nation() {
    let names = wire::names();
    let placed = names.lines().filter(|l| l.starts_with("l\t")).count();
    assert_eq!(placed, include_str!("../art/leaders.txt").lines().count());
}

#[test]
fn whatever_a_page_sends_is_one_act_or_nothing() {
    assert_eq!(
        wire::read_act(b"\x00\x03Ann"),
        Some(Act::Join("Ann".into()))
    );
    assert_eq!(
        wire::read_act(&[3, 1, 0, 0, 0, 9, 0, 8, 0]),
        Some(Act::Go {
            unit: 1,
            x: 9,
            y: 8
        })
    );
    let wrong: [&[u8]; 7] = [
        b"",
        b"\x00\x05Ann",
        b"\x00\x02\xff\xfe",
        b"\x01\x02",
        b"\x01\x01\x00",
        b"\x0a\x65\x00",
        b"\xff",
    ];
    for bytes in wrong {
        assert_eq!(wire::read_act(bytes), None, "{bytes:?}");
    }
}
