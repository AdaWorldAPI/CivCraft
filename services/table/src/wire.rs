//! What goes between the table and a page: numbers, little-endian, in a fixed order, and texts
//! with their length in front. `page.html` reads the same order.

use crate::table::{Key, LONGEST_NAME, Seat, Table, idle};
use civcraft_sim::agent_api::{
    Building, Pact, Pending, Production, SeatView, Tech, Terrain, UnitKind, WorkKind,
};
use std::time::Instant;

// Orders to a unit that need nothing else.
pub const FOUND: u8 = 0;
pub const FORTIFY: u8 = 1;
pub const WAKE: u8 = 2;
pub const STOP: u8 = 3;
pub const DISBAND: u8 = 4;

/// The longest thing a page may send.
pub const LONGEST_ACT: usize = 2 + LONGEST_NAME;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Join(String),
    Ready(bool),
    /// Gives a seat back to the computer.
    Leave(u8),
    Go {
        unit: u32,
        x: u16,
        y: u16,
    },
    Unit {
        unit: u32,
        order: u8,
    },
    Work {
        unit: u32,
        job: u8,
    },
    Build {
        city: u32,
        unit: bool,
        item: u16,
    },
    Hurry(u32),
    Research(u16),
    Free(u16),
    Rates {
        science: u8,
        luxury: u8,
    },
    Govern(u8),
    Captured {
        raze: bool,
    },
    War(u8),
    Peace(u8),
}

struct Read<'a>(&'a [u8]);

impl Read<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn flag(&mut self) -> Option<bool> {
        self.u8().filter(|b| *b < 2).map(|b| b == 1)
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn text(&mut self) -> Option<String> {
        let length = usize::from(self.u8()?);
        let (text, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        String::from_utf8(text.to_vec()).ok()
    }
}

/// `None` for anything that is not exactly one act.
#[must_use]
pub fn read_act(bytes: &[u8]) -> Option<Act> {
    let mut r = Read(bytes);
    let act = match r.u8()? {
        0 => Act::Join(r.text()?),
        1 => Act::Ready(r.flag()?),
        2 => Act::Leave(r.u8()?),
        3 => Act::Go {
            unit: r.u32()?,
            x: r.u16()?,
            y: r.u16()?,
        },
        4 => Act::Unit {
            unit: r.u32()?,
            order: r.u8()?,
        },
        5 => Act::Work {
            unit: r.u32()?,
            job: r.u8()?,
        },
        6 => Act::Build {
            city: r.u32()?,
            unit: r.flag()?,
            item: r.u16()?,
        },
        7 => Act::Hurry(r.u32()?),
        8 => Act::Research(r.u16()?),
        9 => Act::Free(r.u16()?),
        10 => Act::Rates {
            science: r.u8().filter(|s| *s <= 100)?,
            luxury: r.u8().filter(|l| *l <= 100)?,
        },
        11 => Act::Govern(r.u8()?),
        12 => Act::Captured { raze: r.flag()? },
        13 => Act::War(r.u8()?),
        14 => Act::Peace(r.u8()?),
        _ => return None,
    };
    r.0.is_empty().then_some(act)
}

#[derive(Default)]
struct Write(Vec<u8>);

impl Write {
    fn u8(&mut self, n: u8) {
        self.0.push(n);
    }
    fn flag(&mut self, b: bool) {
        self.u8(u8::from(b));
    }
    /// Anything that does not fit is as large as can be told.
    fn small(&mut self, n: impl TryInto<u8>) {
        self.u8(n.try_into().unwrap_or(u8::MAX));
    }
    fn u16(&mut self, n: impl TryInto<u16>) {
        let n: u16 = n.try_into().unwrap_or(u16::MAX);
        self.0.extend(n.to_le_bytes());
    }
    fn u32(&mut self, n: u32) {
        self.0.extend(n.to_le_bytes());
    }
    fn i32(&mut self, n: i32) {
        self.0.extend(n.to_le_bytes());
    }
    fn text(&mut self, text: &str) {
        let mut end = text.len().min(255);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.small(end);
        self.0.extend(&text.as_bytes()[..end]);
    }
}

pub type KeptSeat = (Key, bool, String);

#[must_use]
pub fn write_seats(seats: &[Seat]) -> Vec<u8> {
    let mut w = Write::default();
    for s in seats {
        w.0.extend(s.key);
        w.flag(s.taken);
        w.text(&s.name);
    }
    w.0
}

#[must_use]
pub fn read_seats(bytes: &[u8]) -> Option<Vec<KeptSeat>> {
    let mut r = Read(bytes);
    let mut seats = Vec::new();
    while !r.0.is_empty() {
        seats.push((r.take()?, r.flag()?, r.text()?));
    }
    Some(seats)
}

fn place(building: Building) -> u16 {
    let at = Building::all().position(|b| b == building);
    at.and_then(|at| at.try_into().ok()).unwrap_or(u16::MAX)
}

/// How a production is told: whether it is a unit, and its number among its kind.
#[must_use]
pub fn item(production: Production) -> (bool, u16) {
    match production {
        Production::Unit(kind) => (true, kind.index().try_into().unwrap_or(u16::MAX)),
        Production::Building(building) => (false, place(building)),
    }
}

fn job(kind: WorkKind) -> &'static str {
    match kind {
        WorkKind::Road => "Road",
        WorkKind::Railroad => "Railroad",
        WorkKind::Irrigation => "Irrigate",
        WorkKind::Cultivate => "Clear the land",
        WorkKind::Plant => "Plant a forest",
        WorkKind::Pillage(_) => "Pillage",
        WorkKind::BuildBase(base) => base.name(),
        WorkKind::Clean(_) => "Clean up",
        WorkKind::Mine => "Mine",
        WorkKind::Colony => "Colony",
    }
}

/// The version of the sheets and the names behind the numbers, for the page to fetch once: a
/// line for each thing, a letter
/// for what it is in front, parts separated by tabs. Advances and resources tell their number,
/// the others count from 0. A resource we have drawn tells its cell on the sheet.
#[must_use]
pub fn names() -> String {
    let mut lines = format!("v\t{:016x}\n", crate::art::version());
    // What the cities of a nation look like.
    for nation in civcraft_rules::rules::civilizations::all() {
        let (name, noun) = (&nation.name, &nation.noun);
        lines += &format!("c\t{name}\t{}\t{noun}\n", nation.culture_group_index);
        // Where the portrait of its leader stands on their sheet.
        let mut drawn = include_str!("../art/leaders.txt").lines();
        if let Some(cell) = drawn.position(|leader| leader == nation.leader) {
            lines += &format!("l\t{name}\t{cell}\t{}\n", nation.leader);
        }
    }
    for t in Terrain::ALL {
        lines += &format!("t\t{}\n", t.name());
    }
    for kind in UnitKind::all() {
        let s = kind.stats();
        let sort = if s.can_found {
            "settler"
        } else if s.can_work {
            "worker"
        } else if kind.is_naval() {
            "ship"
        } else if kind.is_military() && s.bombard > 0 && s.attack == 0 {
            "gun"
        } else if kind.is_military() && s.moves > 1 {
            "rider"
        } else if kind.is_military() && s.defense > s.attack {
            "guard"
        } else if kind.is_military() {
            "soldier"
        } else {
            "other"
        };
        let (a, d, m) = (s.attack, s.defense, s.moves);
        lines += &format!("u\t{}\t{}\t{a}\t{d}\t{m}\t{sort}\n", kind.name(), s.cost);
    }
    // Where the units that we have drawn ourselves stand: the sheet, and the cell on it.
    for line in include_str!("../art/figures.txt").lines() {
        let (name, place) = line.split_once('\t').unwrap_or_default();
        if let Some(kind) = UnitKind::all().position(|k| k.name() == name) {
            lines += &format!("f\t{kind}\t{place}\n");
        }
    }
    for building in Building::all() {
        let data = building.data();
        lines += &format!("b\t{}\t{}\n", data.name, data.cost);
    }
    for tech in Tech::all() {
        lines += &format!("a\t{}\t{}\n", tech.0, tech.name());
    }
    let all = Terrain::ALL.iter().flat_map(|t| t.resource_options());
    let all: std::collections::BTreeMap<usize, _> = all.map(|&r| (r as usize, r)).collect();
    for (number, resource) in all {
        let mut drawn = include_str!("../art/resources.txt").lines();
        let cell = drawn.position(|name| name == resource.name());
        let cell = cell.map_or(String::new(), |c| format!("\t{c}"));
        lines += &format!("r\t{number}\t{}{cell}\n", resource.name());
    }
    lines
}

/// Everything the page of `seat` shows, and nothing that the seat does not know.
#[must_use]
pub fn state(table: &mut Table, seat: usize, now: Instant) -> Vec<u8> {
    let mut w = Write::default();
    w.0.extend(b"CT1");
    w.u32(table.version);
    w.flag(table.seats[seat].taken);
    w.small(seat);
    w.u32(table.game.turn().unsigned_abs());
    w.u16(table.due.map_or(u64::from(u16::MAX), |due| {
        due.saturating_duration_since(now).as_secs()
    }));
    w.small(table.seats.len());
    for s in &table.seats {
        w.u8(match (s.taken, s.here) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        });
        w.flag(s.ready);
        w.text(&s.name);
    }
    // Whoever has the first seat invites the others.
    let invitations = if seat == 0 { &table.seats[1..] } else { &[] };
    w.small(invitations.len());
    for s in invitations {
        w.0.extend(s.key);
    }
    w.text(&result(table, seat));
    if !table.seats[seat].taken {
        return w.0;
    }
    let news = &table.seats[seat].news;
    w.small(news.len());
    for (turn, text) in news.iter().rev() {
        w.u32(*turn);
        w.text(text);
    }
    let nations: Vec<String> = (0..table.seats.len()).map(|s| table.nation(s)).collect();
    let seen = table.game.seat_session(seat, |turn| {
        let mut w = Write::default();
        let wishes = turn.memory().clone();
        let towns = seen(&mut w, &turn.view(), &nations, &wishes);
        (w, towns)
    });
    let Some((seen, towns)) = seen else {
        w.flag(false);
        return w.0;
    };
    w.flag(true);
    w.0.extend(seen.0);
    w.u16(towns.len());
    for id in towns {
        w.u32(id.get());
        w.text(table.game.city_by_id(id).map_or("", |c| c.name.as_str()));
    }
    w.0
}

fn result(table: &Table, seat: usize) -> String {
    match table.game.game_result() {
        None => String::new(),
        Some((_, Some(winner))) if winner == seat => "You have won!".into(),
        Some((_, Some(winner))) => {
            let s = table.seats.get(winner).filter(|s| s.taken);
            let by = s.map_or(String::new(), |s| format!(" ({})", s.name));
            format!("The game is over. {}{by} has won.", table.nation(winner))
        }
        Some((_, None)) => "The game is over.".into(),
    }
}

/// Gives the cities it knows, for their names.
fn seen(
    w: &mut Write,
    view: &SeatView<'_>,
    nations: &[String],
    wishes: &Vec<u8>,
) -> Vec<civcraft_sim::agent_api::CityId> {
    let relations = view.relations();
    for (other, nation) in nations.iter().enumerate() {
        let relation = relations.iter().find(|r| r.rival == other);
        let known = other == view.seat() || relation.is_some();
        w.text(if known { nation } else { "" });
        w.flag(relation.is_some_and(|r| r.pact == Pact::War));
        w.flag(crate::person::wants_peace(wishes, other));
    }
    let size = view.map_size();
    w.u16(size.width);
    w.u16(size.height);
    w.flag(size.wraps_horizontally);
    let mut tiles = vec![[0u8; 6]; (size.width * size.height).max(0) as usize];
    for (x, y, t) in view.known_tiles() {
        let bits = [
            t.river,
            t.road,
            t.railroad,
            t.irrigation,
            t.mine,
            t.hut,
            t.visible,
            t.pollution,
        ];
        let flags = (0..).zip(bits).map(|(i, b)| u8::from(b) << i).sum();
        let plus_one = |n: usize| u8::try_from(n + 1).unwrap_or(0);
        tiles[(y * size.width + x) as usize] = [
            plus_one(t.terrain as usize),
            flags,
            t.owner.map_or(0, plus_one),
            t.resource.map_or(0, |r| plus_one(r as usize)),
            t.soil as u8,
            t.river_edges,
        ];
    }
    w.0.extend(tiles.iter().flatten());

    let units = view.units();
    w.u16(units.len());
    for u in &units {
        let s = u.kind.stats();
        w.u32(u.id.get());
        w.small(u.kind.index());
        w.u16(u.x);
        w.u16(u.y);
        w.small(u.hp);
        w.small(s.hp);
        w.flag(u.moves_left > 0);
        w.flag(u.busy);
        let founds = s.can_found && u.moves_left > 0 && view.can_found_at(u.x, u.y);
        w.flag(founds);
        let works = s.can_work && u.moves_left > 0 && !u.busy;
        let jobs = if works {
            view.worker_jobs(u.id)
        } else {
            Vec::new()
        };
        w.small(jobs.len());
        for j in jobs {
            w.small(j.turns);
            w.text(job(j.kind));
        }
    }
    let others = view.seen_units();
    w.u16(others.len());
    for u in &others {
        w.small(u.owner);
        w.small(u.kind.index());
        w.u16(u.x);
        w.u16(u.y);
        w.small(u.hp);
    }
    let mut known = view.known_cities();
    known.retain(|c| c.owner != view.seat());
    let own = view.cities();
    w.u16(own.len() + known.len());
    let foreign = known.iter().map(|c| (c.id, c.owner, c.x, c.y, c.size));
    let ours = own.iter().map(|c| (c.id, view.seat(), c.x, c.y, c.size));
    let mut towns = Vec::new();
    for (id, owner, x, y, size) in ours.chain(foreign) {
        w.u32(id.get());
        w.small(owner);
        w.u16(x);
        w.u16(y);
        w.small(size);
        towns.push(id);
    }
    w.u16(own.len());
    for c in &own {
        w.u32(c.id.get());
        let (unit, number) = item(c.production);
        w.flag(unit);
        w.u16(number);
        w.flag(idle(c.production));
        w.i32(c.production.cost());
        w.i32(view.hurry_gold(c.id).unwrap_or(-1));
        let d = view.city_details(c.id);
        let of = |f: &dyn Fn(&civcraft_sim::agent_api::CityDetails) -> i32| d.as_ref().map_or(0, f);
        w.i32(of(&|d| d.food_stored));
        w.i32(of(&|d| d.food_box));
        w.i32(of(&|d| d.food_surplus));
        w.i32(of(&|d| d.shields_stored));
        w.i32(of(&|d| d.shield_surplus));
        w.i32(of(&|d| d.trade));
        let built = d.as_ref().map_or(&[][..], |d| &d.buildings);
        w.small(built.len());
        for &b in built {
            w.u16(place(b));
        }
        w.u16(c.build_choices.len());
        for &p in &c.build_choices {
            let (unit, number) = item(p);
            w.flag(unit);
            w.u16(number);
        }
    }
    w.i32(view.treasury());
    for rate in view.rates() {
        w.small(rate);
    }
    w.small(view.max_rate());
    let budget = view.budget_at_rates(view.rates());
    w.i32(budget.map_or(0, |b| b.net_gold()));
    w.text(view.government().name());
    let governments = view.available_governments();
    w.small(governments.len());
    for g in &governments {
        w.small(g.index());
        w.text(g.name());
    }
    let science = budget.map_or(0, |b| b.science);
    let turns = |t: Tech| view.research_turns_left(t, science).unwrap_or(0);
    let now = view.researching();
    w.u16(now.0);
    w.u16(turns(now));
    let choices = view.research_choices();
    w.u16(choices.len());
    for t in choices {
        w.u16(t.0);
        w.u16(turns(t));
    }
    // What lies between now and the goal, and everything that is known.
    let goal = view.research_goal();
    let path = goal.map_or_else(Default::default, |g| view.research_path(g));
    let known: Vec<Tech> = Tech::all().filter(|&t| view.knows_advance(t)).collect();
    for list in [&path[..], &known[..]] {
        w.u16(list.len());
        for t in list {
            w.u16(t.0);
        }
    }
    let pending = view.pending();
    let captured = pending.iter().find_map(|p| match p {
        Pending::Capture(city) => Some(city.get()),
        Pending::FreeAdvance(_) => None,
    });
    w.u32(captured.unwrap_or(u32::MAX));
    let free = pending.iter().find_map(|p| match p {
        Pending::FreeAdvance(techs) => Some(techs.as_slice()),
        Pending::Capture(_) => None,
    });
    let free = free.unwrap_or(&[]);
    w.small(free.len());
    for t in free {
        w.u16(t.0);
    }
    towns
}
