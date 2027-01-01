//! From a city that was lost back to the last order that could have kept it.
//!
//! A saved game is loaded and played on, with every other nation under the game's own rules.
//! That is what happened. Before each turn the game is copied. When the seat loses a city, the
//! finder goes back turn by turn: from the copy of that turn it plays the lanes `W0`, the
//! player as it is, and `W1..`, the same player with one more order ([`Order`]), all with the
//! same new dice. The outcome was fixed beforehand: the city is still ours [`AFTER`] turns
//! after it fell. [`judge`] says which lane is a cause.
//!
//! In every lane the player sees what it would have seen. Only the order comes from outside,
//! so a finding says that the order would have helped, not that the player could have known.

pub mod lane;

pub use trial_judge as judge;

use civcraft_sim::agent_api::{AgentId, AgentRegistry, CityId};
use civcraft_sim::scenario::{Simulation, fixtures::WorldBuilder};
use judge::{GAMES, Outcomes, Trials, Verdict, clearly_better};
use lance_graph_thought_git::slots::SlotPool;
use lane::{Given, Order, Seen};
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The city must still stand this many turns after the turn on which it fell.
pub const AFTER: u32 = 5;
/// A foreign soldier this close to the city counts as in sight of it.
pub const NEAR: i32 = 4;

#[derive(Clone, Debug)]
pub struct Options {
    /// Turns to play on from the save.
    pub turns: u32,
    /// Decisions to go back from a loss at most.
    pub back: usize,
    pub threads: usize,
    /// Makes the dice of the lanes; another value is another run.
    pub seed: u64,
    /// Lanes that give no order and only have other dice: how often is that a cause?
    pub null: bool,
}

/// One turn's lanes.
#[derive(Clone, Debug)]
pub struct Tried {
    pub turn: u32,
    /// How many foreign soldiers the seat saw near the city.
    pub in_sight: usize,
    pub orders: Vec<Order>,
    /// The trials of `W0` and of every order.
    pub trials: Vec<Trials>,
    pub verdict: Verdict,
}

impl Tried {
    /// How often `W0` kept the city with other dice.
    #[must_use]
    pub fn kept_anyway(&self) -> f64 {
        let games = self.trials[0].concat();
        judge::kept(&games) as f64 / games.len() as f64
    }
}

impl Tried {
    /// Whether to look no further back: an order saves the city more often than not, or the
    /// city is still safe more often than not as it is, so that its loss is not on its way yet.
    #[must_use]
    pub fn settles(&self) -> bool {
        self.verdict.lane.is_some() || self.kept_anyway() > 0.5
    }
}

#[derive(Clone, Debug)]
pub struct Loss {
    pub city: CityId,
    pub name: String,
    pub turn: u32,
    /// Who has it now and whether we are at war with them; `None` when it is gone.
    pub taken: Option<(usize, bool)>,
    /// The decisions, the last one first, up to the first that settles it ([`Tried::settles`]).
    pub tried: Vec<Tried>,
}

/// A game before a turn, and the turn the seat plays in it.
#[derive(Clone)]
struct Before {
    game: Simulation,
    turn: u32,
}

/// Loads a save and gives `seat` to its own player, or to `player`. A seat that a person or the
/// classic AI played has to name one.
///
/// # Errors
/// When the save cannot be read, or the seat has no player whose turns can be repeated.
pub fn load(
    path: &Path,
    seat: usize,
    player: Option<&str>,
) -> Result<(Simulation, AgentId), String> {
    let players = border_recipes::registry();
    let mut game = Simulation::load_campaign_with_agents(path, players)
        .map_err(|e| format!("cannot load {}: {e}", path.display()))?;
    game.enable_all_civilizations_as_ai();
    let name = player.or(game.seat_agent_name(seat));
    let name = name.ok_or_else(|| {
        format!("seat {seat} has no Sonata player in this save: name one with --as")
    })?;
    let entry = players.by_name(name);
    let entry = entry.ok_or_else(|| format!("there is no player {name}"))?;
    if lane::registry(entry.id, None).is_none() {
        return Err(format!("{name} cannot be given another order"));
    }
    if !game.set_agent_seat(seat, entry.id) {
        return Err(format!("there is no seat {seat}"));
    }
    game.configure_agent_profile(seat, None)?;
    Ok((game, entry.id))
}

/// Spreads a number over all 64 bits (splitmix64), so that no two seeds are neighbours.
#[must_use]
pub fn spread(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn ours(game: &Simulation, seat: usize, city: CityId) -> bool {
    game.city_by_id(city).is_some_and(|c| c.owner == seat)
}

/// The game as far as an order could have changed it.
fn fingerprint(game: &Simulation) -> u64 {
    let mut hash = std::hash::DefaultHasher::new();
    for u in game.units() {
        (u.id.get(), u.owner, u.x, u.y, u.hp).hash(&mut hash);
    }
    for c in game.cities() {
        (c.id.get(), c.owner, c.size, c.shields).hash(&mut hash);
    }
    for p in game.players() {
        p.gold.hash(&mut hash);
    }
    hash.finish()
}

fn attach(game: &mut Simulation, registry: AgentRegistry) {
    game.attach_agents(registry).expect("the seat's own agent");
}

#[derive(Clone)]
struct Finder {
    seat: usize,
    id: AgentId,
    options: Options,
}

/// A lane to play: its player, and in a null run its own dice.
struct Course {
    registry: AgentRegistry,
    dice: u64,
}

impl Finder {
    /// Plays a trial of every course from the same copy: whether each game kept the city, and
    /// how the game stood at the end.
    fn trial(
        &self,
        from: &Simulation,
        (city, until): (CityId, u32),
        courses: &[&Course],
        (trial, dice): (usize, u64),
    ) -> Vec<Vec<(bool, u64)>> {
        let games = GAMES[trial];
        let next = AtomicUsize::new(0);
        // A game cannot be shared between threads, so each has its own copy to start from.
        let work = |from: Simulation| {
            let mut done = Vec::new();
            loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some(course) = courses.get(at / games) else {
                    return done;
                };
                let label = [trial as u64, (at % games) as u64, course.dice];
                let seed = label.into_iter().fold(dice, |s, part| spread(s ^ part));
                let mut game = from.clone();
                attach(&mut game, course.registry);
                WorldBuilder::new(&mut game).random_seed(seed as u32);
                for _ in 0..until {
                    game.simulate_turn();
                }
                done.push((at, (ours(&game, self.seat, city), fingerprint(&game))));
            }
        };
        let mut all = vec![vec![(false, 0); games]; courses.len()];
        std::thread::scope(|scope| {
            let threads: Vec<_> = (0..self.options.threads)
                .map(|_| {
                    let (from, work) = (from.clone(), &work);
                    scope.spawn(move || work(from))
                })
                .collect();
            for thread in threads {
                for (at, end) in thread.join().expect("a game played out") {
                    all[at / games][at % games] = end;
                }
            }
        });
        all
    }

    /// Tries the other orders of one turn.
    fn try_turn(&self, pool: &mut SlotPool, before: &Before, city: CityId, lost: u32) -> Tried {
        let until = lost - before.turn + 1 + AFTER;
        let dice = spread(
            self.options.seed ^ spread(u64::from(before.turn) << 32 | u64::from(city.get())),
        );
        let course = |order: Option<Order>, dice| {
            let turn = before.turn;
            let given = order.map(|order| Given { order, city, turn });
            let (registry, _) = lane::registry(self.id, given).expect("checked when loading");
            Course { registry, dice }
        };
        let own = course(None, 0);
        let mut others: Vec<(Order, Course)> = Order::ALL
            .into_iter()
            .enumerate()
            .map(|(i, order)| {
                let null = self.options.null;
                (
                    order,
                    course(
                        (!null).then_some(order),
                        if null { i as u64 + 1 } else { 0 },
                    ),
                )
            })
            .collect();
        let goal = (city, until);
        let courses: Vec<&Course> = [&own]
            .into_iter()
            .chain(others.iter().map(|o| &o.1))
            .collect();
        let mut first = self.trial(&before.game, goal, &courses, (0, dice));
        // An order that changed nothing in any game is no lane, nor is one that only repeats
        // another: the player gave it anyway, or could not carry it out.
        let mut at = 1;
        while at < first.len() {
            if first[..at].contains(&first[at]) {
                first.remove(at);
                others.remove(at - 1);
            } else {
                at += 1;
            }
        }
        let outcomes = |games: &Vec<(bool, u64)>| games.iter().map(|g| g.0).collect::<Outcomes>();
        let mut trials: Vec<Trials> = first.iter().map(|games| vec![outcomes(games)]).collect();
        let clear: Vec<usize> = (1..trials.len())
            .filter(|&i| clearly_better(&trials[0][0], &trials[i][0]))
            .collect();
        if !clear.is_empty() {
            let again: Vec<usize> = [0].into_iter().chain(clear).collect();
            let of = |&i: &usize| if i == 0 { &own } else { &others[i - 1].1 };
            let courses: Vec<&Course> = again.iter().map(of).collect();
            let second = self.trial(&before.game, goal, &courses, (1, dice));
            for (i, games) in again.into_iter().zip(second) {
                trials[i].push(outcomes(&games));
            }
        }
        let verdict = judge::judge(pool, &trials[0], &trials[1..]);
        Tried {
            turn: before.turn,
            in_sight: self.in_sight(&before.game, city),
            orders: others.into_iter().map(|o| o.0).collect(),
            trials,
            verdict,
        }
    }

    fn in_sight(&self, game: &Simulation, city: CityId) -> usize {
        let Some(at) = game.city_by_id(city).map(|c| (c.x, c.y)) else {
            return 0;
        };
        let near = |u: &&civcraft_sim::scenario::Unit| {
            u.owner != self.seat
                && u.kind.is_military()
                && game.map_distance(u.x, u.y, at.0, at.1) <= NEAR
                && game.unit_visible_to(self.seat, u)
        };
        game.units().iter().filter(near).count()
    }
}

/// A city that was just lost, with the game as it was before each of the last turns. Nothing
/// has been tried yet. It needs nothing of the game that goes on, so another thread can take it.
#[derive(Clone)]
pub struct Case {
    finder: Finder,
    loss: Loss,
    past: Vec<Before>,
}

impl Case {
    /// The loss as far as it is known.
    #[must_use]
    pub fn loss(&self) -> &Loss {
        &self.loss
    }

    /// Looks for the last order that could have kept the city.
    ///
    /// # Panics
    /// When a copy of the game, played on with its own dice, does not lose the city again: then
    /// a lane would not start from what really happened.
    #[must_use]
    pub fn settle(self, pool: &mut SlotPool) -> Loss {
        let Self {
            finder,
            mut loss,
            past,
        } = self;
        let (registry, _) = lane::registry(finder.id, None).expect("checked by Watch::new");
        for before in past.iter().rev() {
            let mut again = before.game.clone();
            attach(&mut again, registry);
            for _ in before.turn..=loss.turn {
                again.simulate_turn();
            }
            assert!(
                !ours(&again, finder.seat, loss.city),
                "the copy of turn {} differs",
                before.turn
            );
            let tried = finder.try_turn(pool, before, loss.city, loss.turn);
            let settled = tried.settles();
            loss.tried.push(tried);
            if settled && !finder.options.null {
                break;
            }
        }
        loss
    }
}

/// How the seat stands some turns after a loss.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// The city in question is ours.
    pub city: bool,
    /// Our cities without it.
    pub others: usize,
    /// The size of all our cities together, with it.
    pub people: i32,
}

impl Case {
    /// Plays on from `turn` with `order`, or as it was played, until `after` turns after the
    /// loss. One game for each of `dice`, and in it how the seat stood at each of `after`,
    /// which must rise. The dice are none that [`Case::settle`] uses.
    ///
    /// # Panics
    /// When the city was not ours on `turn`, or that is longer ago than was looked back.
    #[must_use]
    pub fn aftermath(
        &self,
        (turn, order): (u32, Option<Order>),
        after: &[u32],
        dice: std::ops::Range<u64>,
    ) -> Vec<Vec<Standing>> {
        let Finder { seat, id, options } = &self.finder;
        let before = self.past.iter().find(|b| b.turn == turn);
        let before = before.expect("a turn of this case");
        let city = self.loss.city;
        let given = order.map(|order| Given { order, city, turn });
        let (registry, _) = lane::registry(*id, given).expect("checked when loading");
        let lost = self.loss.turn;
        let next = std::sync::atomic::AtomicU64::new(dice.start);
        let play = |mut from: Simulation| {
            attach(&mut from, registry);
            let mut done = Vec::new();
            loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                if at >= dice.end {
                    return done;
                }
                let mut game = from.clone();
                let label = [u64::from(turn), u64::from(city.get()), at, options.seed];
                let seed = label.into_iter().fold(2, |s, part| spread(s ^ part));
                WorldBuilder::new(&mut game).random_seed(seed as u32);
                let mut played = turn;
                let stands = after.iter().map(|after| {
                    while played <= lost + after {
                        game.simulate_turn();
                        played += 1;
                    }
                    Standing {
                        city: ours(&game, *seat, city),
                        others: game.cities_owned_by(*seat).filter(|c| c.id != city).count(),
                        people: game.cities_owned_by(*seat).map(|c| c.size).sum(),
                    }
                });
                done.push((at, stands.collect()));
            }
        };
        let mut games: Vec<(u64, Vec<Standing>)> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..options.threads)
                .map(|_| {
                    let (from, play) = (before.game.clone(), &play);
                    scope.spawn(move || play(from))
                })
                .collect();
            let games = threads
                .into_iter()
                .map(|t| t.join().expect("a game played out"));
            games.flatten().collect()
        });
        games.sort_by_key(|game| game.0);
        games.into_iter().map(|game| game.1).collect()
    }
}

/// A game that is played on turn by turn while the finder watches the cities of one seat.
pub struct Watch {
    finder: Finder,
    game: Simulation,
    past: VecDeque<Before>,
    seen: &'static Seen,
}

impl Watch {
    /// Watches `seat`, which agent `id` plays.
    ///
    /// # Errors
    /// When the turns of that player cannot be repeated with another order.
    pub fn new(
        mut game: Simulation,
        (seat, id): (usize, AgentId),
        options: Options,
    ) -> Result<Self, String> {
        let lane = lane::registry(id, None);
        let (registry, seen) = lane.ok_or("this player cannot be given another order")?;
        game.attach_agents(registry).map_err(|e| e.to_string())?;
        Ok(Self {
            finder: Finder { seat, id, options },
            game,
            past: VecDeque::new(),
            seen,
        })
    }

    #[must_use]
    pub fn game(&self) -> &Simulation {
        &self.game
    }

    /// Plays one turn, unless the game is over. A case for each city the seat lost in it.
    pub fn turn(&mut self) -> Vec<Case> {
        if self.game.game_over().is_some() {
            return Vec::new();
        }
        let seat = self.finder.seat;
        let before = self.game.clone();
        let held: Vec<_> = self
            .game
            .cities_owned_by(seat)
            .map(|c| (c.id, c.name.clone()))
            .collect();
        self.game.simulate_turn();
        let turn = self.seen.load(Ordering::Relaxed);
        self.past.push_back(Before { game: before, turn });
        if self.past.len() > self.finder.options.back {
            self.past.pop_front();
        }
        let lost = held
            .into_iter()
            .filter(|(city, _)| !ours(&self.game, seat, *city));
        lost.map(|(city, name)| Case {
            finder: self.finder.clone(),
            loss: Loss {
                city,
                name,
                turn,
                taken: self
                    .game
                    .city_by_id(city)
                    .map(|c| (c.owner, self.game.at_war(seat, c.owner))),
                tried: Vec::new(),
            },
            past: self
                .past
                .iter()
                .filter(|b| ours(&b.game, seat, city))
                .cloned()
                .collect(),
        })
        .collect()
    }
}

/// Plays the loaded game on for [`Options::turns`] and returns every lost city, see
/// [`Case::settle`]. `found` hears of every loss as soon as it is settled.
///
/// # Panics
/// When `id` is not a player that [`load`] accepts, and as [`Case::settle`] does.
pub fn find(
    game: Simulation,
    seat: (usize, AgentId),
    options: &Options,
    mut found: impl FnMut(&Loss),
) -> Vec<Loss> {
    let mut losses = Vec::new();
    let mut watch = Watch::new(game, seat, options.clone()).expect("checked when loading");
    let mut pool = judge::lanes();
    for _ in 0..options.turns {
        for case in watch.turn() {
            let loss = case.settle(&mut pool);
            found(&loss);
            losses.push(loss);
        }
    }
    losses
}
