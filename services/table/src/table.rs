//! One game and who sits at it. A seat belongs to whoever has its key. Until somebody takes it,
//! and after they have given it back, a computer plays it.
//!
//! Everybody moves at the same time. The next round begins when everyone who is there is ready,
//! or some time after the first one was. While nobody is there, the game waits.

use crate::person::{self, COMPUTER, PERSON, registry};
use crate::wire::{self, Act};
use civcraft_mapgen::{MapSize, world_setup::WorldSetup};
use civcraft_sim::agent_api::{
    Building, CaptureResponse, CityId, Command, Pact, Production, SeatTurn, SeatView, Tech,
    TilePos, UnitId, UnitKind, eight_way_direction_between,
};
use civcraft_sim::scenario::Simulation;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub type Key = [u8; 16];

/// Who has not been heard of for this long is away, and nobody waits for them.
const AWAY: Duration = Duration::from_secs(40);
/// News a seat can read back.
const KEPT: usize = 40;
pub const LONGEST_NAME: usize = 24;

pub struct Seat {
    pub key: Key,
    /// Empty until somebody has taken the seat.
    pub name: String,
    pub taken: bool,
    pub ready: bool,
    pub here: bool,
    heard: Option<Instant>,
    pub news: VecDeque<(u32, String)>,
}

pub struct Table {
    pub game: Simulation,
    pub seats: Vec<Seat>,
    /// Grows with everything that a page would show differently.
    pub version: u32,
    /// When the next round begins at the latest.
    pub due: Option<Instant>,
    /// How long the others have once the first is ready.
    patience: Duration,
    save: Option<PathBuf>,
}

fn new_key() -> Key {
    let mut key = Key::default();
    getrandom::fill(&mut key).expect("the system has random numbers");
    key
}

/// What a person is told about after a round: the difference to what they last saw.
struct Before {
    cities: BTreeMap<CityId, (String, Vec<Building>)>,
    units: BTreeMap<UnitId, UnitKind>,
    advances: BTreeSet<usize>,
    wars: BTreeSet<usize>,
    met: BTreeSet<usize>,
}

impl Table {
    /// A new game for as many as the map has seats, or the one that was saved at `save`.
    ///
    /// # Errors
    /// The game that was saved cannot be read. It is not overwritten.
    pub fn open(seed: u64, patience: Duration, save: Option<PathBuf>) -> Result<Self, String> {
        let kept = save.as_deref().filter(|path| path.exists());
        let (game, seats) = if let Some(path) = kept {
            let game = Simulation::load_campaign_with_agents(path, registry());
            let game = game.map_err(|e| format!("{}: {e}", path.display()))?;
            let keys = std::fs::read(path.with_extension("seats"));
            let keys = keys.map_err(|e| format!("the seats of {}: {e}", path.display()))?;
            let seats = wire::read_seats(&keys).ok_or("the seats that were saved are broken")?;
            (game, seats)
        } else {
            let mut game = Simulation::new(WorldSetup::default_for(MapSize::Tiny).generate(seed));
            game.enable_all_civilizations_as_ai();
            game.attach_agents(registry()).map_err(|e| e.to_string())?;
            let seats = (0..game.civilization_count()).map(|_| (new_key(), false, String::new()));
            (game, seats.collect())
        };
        if seats.len() != game.civilization_count() {
            return Err("the seats that were saved belong to another game".into());
        }
        let seats = seats.into_iter().map(|(key, taken, name)| Seat {
            key,
            name,
            taken,
            ready: false,
            here: false,
            heard: None,
            news: VecDeque::new(),
        });
        let mut table = Self {
            game,
            seats: seats.collect(),
            version: 1,
            due: None,
            patience,
            save,
        };
        for seat in 0..table.seats.len() {
            if !table.seats[seat].taken && table.game.seat_agent_name(seat) != Some(COMPUTER) {
                table.give_to_computer(seat)?;
            }
        }
        table.keep();
        Ok(table)
    }

    fn give_to_computer(&mut self, seat: usize) -> Result<(), String> {
        let id = registry().by_name(COMPUTER).expect("the game has it").id;
        self.game.hand_over_seat(seat, id);
        self.game.configure_agent_profile(seat, None).map(|_| ())
    }

    /// Saves the game and who sits where. A table that cannot be saved goes on.
    fn keep(&self) {
        let Some(path) = &self.save else { return };
        let seats = path.with_extension("seats");
        // The seats first: a game without them could not be gone on with.
        let fresh = seats.with_extension("seats.new");
        let kept = std::fs::write(&fresh, wire::write_seats(&self.seats))
            .and_then(|()| std::fs::rename(&fresh, &seats))
            .and_then(|()| self.game.save_campaign(path));
        if let Err(e) = kept {
            eprintln!("the game could not be saved: {e}");
        }
    }

    /// The seat this key belongs to. Whoever asks is there.
    pub fn seat_of(&mut self, key: &[u8], now: Instant) -> Option<usize> {
        let seat = self.seats.iter().position(|s| s.key == key)?;
        let s = &mut self.seats[seat];
        s.heard = Some(now);
        if s.taken && !s.here {
            s.here = true;
            self.version += 1;
        }
        Some(seat)
    }

    /// Notices who has gone away and begins the next round when it is time.
    pub fn tick(&mut self, now: Instant) {
        for s in &mut self.seats {
            let here = s.taken && s.heard.is_some_and(|heard| now - heard < AWAY);
            if s.here != here {
                s.here = here;
                self.version += 1;
            }
        }
        let here: Vec<&Seat> = self.seats.iter().filter(|s| s.here).collect();
        if here.is_empty() || !here.iter().any(|s| s.ready) || self.over() {
            self.due = None;
            return;
        }
        let all = here.iter().all(|s| s.ready);
        if self.due.is_none() {
            self.version += 1;
        }
        let due = *self.due.get_or_insert(now + self.patience);
        if all || now >= due {
            self.round();
        }
    }

    #[must_use]
    pub fn over(&self) -> bool {
        self.game.game_result().is_some()
    }

    fn round(&mut self) {
        let people: Vec<usize> = (0..self.seats.len())
            .filter(|&s| self.seats[s].taken)
            .collect();
        let before: Vec<Option<Before>> = people.iter().map(|&s| self.look(s)).collect();
        self.game.simulate_turn();
        for (&seat, before) in people.iter().zip(before) {
            let after = self.look(seat);
            for text in self.news(before.as_ref(), after.as_ref()) {
                self.tell(seat, text);
            }
        }
        for s in &mut self.seats {
            s.ready = false;
        }
        self.due = None;
        self.version += 1;
        self.keep();
    }

    fn tell(&mut self, seat: usize, text: String) {
        let turn = self.game.turn().unsigned_abs();
        let news = &mut self.seats[seat].news;
        news.push_back((turn, text));
        if news.len() > KEPT {
            news.pop_front();
        }
    }

    fn look(&mut self, seat: usize) -> Option<Before> {
        let mut seen = self.game.seat_session(seat, |turn| {
            let view = turn.view();
            let cities = view.cities().into_iter().map(|c| {
                let built = view.city_details(c.id).map_or(Vec::new(), |d| d.buildings);
                (c.id, (String::new(), built))
            });
            let relations = view.relations();
            Before {
                cities: cities.collect(),
                units: view.units().into_iter().map(|u| (u.id, u.kind)).collect(),
                advances: Tech::all()
                    .filter(|&t| view.knows_advance(t))
                    .map(|t| t.0)
                    .collect(),
                wars: relations
                    .iter()
                    .filter(|r| r.pact == Pact::War)
                    .map(|r| r.rival)
                    .collect(),
                met: relations.iter().map(|r| r.rival).collect(),
            }
        })?;
        for (id, (name, _)) in &mut seen.cities {
            name.clone_from(&self.game.city_by_id(*id)?.name);
        }
        Some(seen)
    }

    #[must_use]
    pub fn nation(&self, seat: usize) -> String {
        let player = self.game.players().get(seat);
        player.map_or_else(|| "The barbarians".into(), |p| p.name.clone())
    }

    /// The nation, and who plays it if that is somebody at the table.
    fn who(&self, seat: usize) -> String {
        match self.seats.get(seat) {
            Some(s) if s.taken => format!("{} ({})", self.nation(seat), s.name),
            _ => self.nation(seat),
        }
    }

    fn news(&self, before: Option<&Before>, after: Option<&Before>) -> Vec<String> {
        let (Some(before), Some(after)) = (before, after) else {
            return match before {
                Some(_) => vec!["Your nation has fallen.".into()],
                None => Vec::new(),
            };
        };
        let mut news = Vec::new();
        for &rival in after.met.difference(&before.met) {
            news.push(format!("You have met {}.", self.who(rival)));
        }
        for &rival in after.wars.difference(&before.wars) {
            if before.met.contains(&rival) {
                news.push(format!("You are at war with {}!", self.who(rival)));
            }
        }
        for &rival in before.wars.difference(&after.wars) {
            news.push(format!("There is peace with {}.", self.who(rival)));
        }
        let new = after.advances.difference(&before.advances);
        for tech in new.filter_map(|&t| Tech::from_index(t)) {
            news.push(format!("Your scholars have discovered {}.", tech.name()));
        }
        for (id, (name, _)) in &before.cities {
            if !after.cities.contains_key(id) {
                news.push(format!("You have lost {name}!"));
            }
        }
        for (id, (name, built)) in &after.cities {
            let old = before.cities.get(id).map_or(&[][..], |c| &c.1);
            for building in built.iter().filter(|b| !old.contains(b)) {
                news.push(format!("{name} has finished {}.", building.data().name));
            }
        }
        for kind in lost(&before.units, &after.units) {
            news.push(format!("You have lost {kind}."));
        }
        for kind in lost(&after.units, &before.units) {
            news.push(format!("New: {kind}."));
        }
        news
    }

    /// Does what the page of `seat` asks for. `Err` says why not.
    ///
    /// # Errors
    /// The game refuses it, or it makes no sense.
    pub fn act(&mut self, seat: usize, act: Act) -> Result<(), String> {
        if let Act::Join(name) = act {
            return self.join(seat, &name);
        }
        if !self.seats[seat].taken {
            return Err("Take the seat first.".into());
        }
        match act {
            Act::Ready(ready) => {
                self.seats[seat].ready = ready;
                self.version += 1;
                Ok(())
            }
            Act::Leave(which) => self.leave(seat, usize::from(which)),
            act => {
                let result = self
                    .game
                    .seat_session(seat, |turn| command(turn, &act))
                    .unwrap_or_else(|| Err("Nothing can be done any more.".into()));
                self.version += 1;
                match result {
                    Ok(Some(text)) => {
                        self.tell(seat, text);
                        Ok(())
                    }
                    Ok(None) => Ok(()),
                    Err(why) => Err(why),
                }
            }
        }
    }

    fn join(&mut self, seat: usize, name: &str) -> Result<(), String> {
        let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
        if name.is_empty() || name.len() > LONGEST_NAME {
            return Err(format!("A name has 1 to {LONGEST_NAME} letters."));
        }
        if !self.seats[seat].taken {
            self.game.hand_over_seat(seat, PERSON);
            self.tell(
                seat,
                format!("Welcome, {name}. You lead {}.", self.nation(seat)),
            );
        }
        let s = &mut self.seats[seat];
        (s.name, s.taken, s.here, s.ready) = (name, true, true, false);
        self.version += 1;
        self.keep();
        Ok(())
    }

    /// Everyone may give up their own seat, and whoever has the first one any other.
    fn leave(&mut self, seat: usize, which: usize) -> Result<(), String> {
        if which >= self.seats.len() || (which != seat && seat != 0) {
            return Err("Only the host can do that.".into());
        }
        self.give_to_computer(which)?;
        let s = &mut self.seats[which];
        (s.taken, s.here, s.ready) = (false, false, false);
        s.name.clear();
        self.version += 1;
        self.keep();
        Ok(())
    }
}

/// What is in `before` and no longer in `after`, as "2 Warrior, 1 Settler" in parts.
fn lost(before: &BTreeMap<UnitId, UnitKind>, after: &BTreeMap<UnitId, UnitKind>) -> Vec<String> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, kind) in before.iter().filter(|(id, _)| !after.contains_key(id)) {
        *count.entry(kind.name()).or_default() += 1;
    }
    let text = count.into_iter().map(|(name, n)| match n {
        1 => name.to_owned(),
        n => format!("{n} × {name}"),
    });
    text.collect()
}

fn own_unit(view: &SeatView<'_>, id: u32) -> Option<civcraft_sim::agent_api::OwnUnit> {
    view.units().into_iter().find(|u| u.id.get() == id)
}

fn own_city(view: &SeatView<'_>, id: u32) -> Option<CityId> {
    let cities = view.cities();
    cities.iter().find(|c| c.id.get() == id).map(|c| c.id)
}

/// Turns what the page asks for into the game's command and gives it. The game checks it.
fn command(turn: &mut SeatTurn<'_>, act: &Act) -> Result<Option<String>, String> {
    let refused = |why: &str| Err(why.to_owned());
    let view = turn.view();
    let command = match *act {
        Act::Go { unit, x, y } => return go(turn, unit, (i32::from(x), i32::from(y))),
        Act::Unit { unit, order } => {
            let Some(u) = own_unit(&view, unit) else {
                return refused("That unit is gone.");
            };
            match order {
                wire::FOUND => Command::FoundCity(u.id),
                wire::FORTIFY => Command::Fortify(u.id),
                wire::WAKE => Command::Wake(u.id),
                wire::STOP => Command::CancelOrder(u.id),
                wire::DISBAND => Command::Disband {
                    unit_id: u.id,
                    city_id: None,
                },
                _ => return refused("No such order."),
            }
        }
        Act::Work { unit, job } => {
            let Some(u) = own_unit(&view, unit) else {
                return refused("That unit is gone.");
            };
            match view.worker_jobs(u.id).into_iter().nth(usize::from(job)) {
                Some(option) => Command::Work(u.id, option.kind),
                None => return refused("That work cannot be done here."),
            }
        }
        Act::Build { city, unit, item } => {
            let cities = view.cities();
            let Some(town) = cities.iter().find(|c| c.id.get() == city) else {
                return refused("That city is gone.");
            };
            let wanted = town
                .build_choices
                .iter()
                .find(|&&p| wire::item(p) == (unit, item));
            match wanted {
                Some(&production) => Command::Produce(town.id, production),
                None => return refused("The city cannot build that."),
            }
        }
        Act::Hurry(city) => match own_city(&view, city) {
            Some(id) => Command::RushProduction(id),
            None => return refused("That city is gone."),
        },
        Act::Research(tech) => match Tech::from_index(usize::from(tech)) {
            Some(tech) => Command::Research(tech),
            None => return refused("No such advance."),
        },
        Act::Free(tech) => match Tech::from_index(usize::from(tech)) {
            Some(tech) => Command::ChooseFreeAdvance(tech),
            None => return refused("No such advance."),
        },
        Act::Rates { science, luxury } => {
            let tax = 100 - i32::from(science) - i32::from(luxury);
            Command::SetRates([i32::from(science), tax, i32::from(luxury)])
        }
        Act::Govern(index) => {
            let all = view.available_governments();
            match all.iter().find(|g| g.index() == usize::from(index)) {
                Some(&government) => Command::Government(government),
                None => return refused("That government is not known yet."),
            }
        }
        Act::Captured { raze } => Command::answer_capture(if raze {
            CaptureResponse::Raze
        } else {
            CaptureResponse::Keep
        }),
        Act::War(rival) => Command::CancelPact(usize::from(rival)),
        Act::Peace(rival) => {
            let rival = usize::from(rival);
            if view
                .relations()
                .iter()
                .all(|r| r.rival != rival || r.pact != Pact::War)
            {
                return refused("There is no war with them.");
            }
            // A person is not asked at once: the wish stays, and peace is made when both have it.
            person::want_peace(turn.memory(), rival, true);
            return Ok(Some(
                if turn.apply(Command::ProposeTreaty(rival, person::peace())) {
                    person::want_peace(turn.memory(), rival, false);
                    "Peace is made.".into()
                } else {
                    "You have offered peace. They have not accepted yet.".into()
                },
            ));
        }
        Act::Join(_) | Act::Ready(_) | Act::Leave(_) => return refused("No such order."),
    };
    if turn.apply(command) {
        Ok(None)
    } else {
        refused("That is not possible.")
    }
}

/// One step, which may be an attack, or a longer way that the unit goes on with by itself.
fn go(turn: &mut SeatTurn<'_>, unit: u32, to: (i32, i32)) -> Result<Option<String>, String> {
    let view = turn.view();
    let Some(u) = own_unit(&view, unit) else {
        return Err("That unit is gone.".into());
    };
    let seat = view.seat();
    let units = view.seen_units();
    let foe = units
        .iter()
        .filter(|o| (o.x, o.y) == to && o.owner != seat)
        .map(|o| o.owner);
    let cities = view.known_cities();
    let town = cities
        .iter()
        .filter(|c| (c.x, c.y) == to && c.owner != seat)
        .map(|c| c.owner);
    let in_way: Vec<usize> = foe.chain(town).collect();
    let peace = |rival: usize| {
        let relations = view.relations();
        relations
            .iter()
            .any(|r| r.rival == rival && r.pact != Pact::War)
    };
    if in_way.iter().any(|&rival| peace(rival)) {
        return Err("You are at peace with them. Declare war first.".into());
    }
    let size = view.map_size();
    let from = TilePos::new(u.x, u.y);
    let step = eight_way_direction_between(
        from,
        TilePos::new(to.0, to.1),
        size.wraps_horizontally.then_some(size.width),
    );
    let attacks = !in_way.is_empty();
    let command = match step {
        Some(direction) => Command::MoveByDirection(u.id, direction.index()),
        None if attacks => return Err("Come next to them first.".into()),
        None => Command::GoTo(u.id, to.0, to.1),
    };
    let foes = |v: &SeatView<'_>| {
        let units = v.seen_units();
        units.iter().filter(|o| (o.x, o.y) == to).count()
    };
    let were = foes(&view);
    let accepted = turn.apply(command);
    let view = turn.view();
    match own_unit(&view, unit) {
        None if attacks => Ok(Some(format!("Your {} attacked and fell.", u.kind.name()))),
        Some(now) if attacks && foes(&view) < were => Ok(Some(format!(
            "Your {} has won and has {} left.",
            u.kind.name(),
            now.hp
        ))),
        _ if accepted => Ok(None),
        _ => Err("It cannot go there.".into()),
    }
}

/// The production of every city that waits for an order makes money.
#[must_use]
pub fn idle(production: Production) -> bool {
    production == Production::Building(Building::COINAGE)
}
