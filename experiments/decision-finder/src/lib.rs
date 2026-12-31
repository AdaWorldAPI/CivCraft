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

pub mod judge;
pub mod lane;

use civcraft_agents::AGENTS;
use civcraft_sim::agent_api::{AgentId, AgentRegistry, CityId};
use civcraft_sim::scenario::{Simulation, fixtures::WorldBuilder};
use judge::{GAMES, Outcomes, Trials, Verdict, clearly_better};
use lance_graph_thought_git::slots::SlotPool;
use lane::{Given, Order};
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
    let mut game = Simulation::load_campaign_with_agents(path, AGENTS)
        .map_err(|e| format!("cannot load {}: {e}", path.display()))?;
    game.enable_all_civilizations_as_ai();
    let name = player.or(game.seat_agent_name(seat));
    let name = name.ok_or_else(|| {
        format!("seat {seat} has no Sonata player in this save: name one with --as")
    })?;
    let entry = AGENTS.by_name(name);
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
fn spread(mut x: u64) -> u64 {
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

struct Finder<'a> {
    seat: usize,
    id: AgentId,
    options: &'a Options,
}

/// A lane to play: its player, and in a null run its own dice.
struct Course {
    registry: AgentRegistry,
    dice: u64,
}

impl Finder<'_> {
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

/// Plays the loaded game on and looks for the last order that could have kept each lost city.
/// `found` hears of every loss as soon as it is settled.
///
/// # Panics
/// When a copy of the game, played on with its own dice, does not lose the city again: then a
/// lane would not start from what really happened.
pub fn find(
    mut game: Simulation,
    (seat, id): (usize, AgentId),
    options: &Options,
    mut found: impl FnMut(&Loss),
) -> Vec<Loss> {
    let finder = Finder { seat, id, options };
    let mut pool = judge::lanes();
    let mut losses = Vec::new();
    let mut past: VecDeque<Before> = VecDeque::new();
    let (registry, seen) = lane::registry(id, None).expect("checked when loading");
    attach(&mut game, registry);
    for _ in 0..options.turns {
        if game.game_over().is_some() {
            break;
        }
        let before = game.clone();
        let held: Vec<_> = game
            .cities_owned_by(seat)
            .map(|c| (c.id, c.name.clone()))
            .collect();
        game.simulate_turn();
        let turn = seen.load(Ordering::Relaxed);
        past.push_back(Before { game: before, turn });
        if past.len() > options.back {
            past.pop_front();
        }
        for (city, name) in held {
            if ours(&game, seat, city) {
                continue;
            }
            let mut loss = Loss {
                city,
                name,
                turn,
                taken: game
                    .city_by_id(city)
                    .map(|c| (c.owner, game.at_war(seat, c.owner))),
                tried: Vec::new(),
            };
            for before in past.iter().rev().filter(|b| ours(&b.game, seat, city)) {
                let mut again = before.game.clone();
                attach(&mut again, registry);
                for _ in before.turn..=turn {
                    again.simulate_turn();
                }
                assert!(
                    !ours(&again, seat, city),
                    "the copy of turn {} differs",
                    before.turn
                );
                let tried = finder.try_turn(&mut pool, before, city, turn);
                let settled = tried.settles();
                loss.tried.push(tried);
                if settled && !options.null {
                    break;
                }
            }
            // The copies replayed their turns through the same player.
            seen.store(turn, Ordering::Relaxed);
            found(&loss);
            losses.push(loss);
        }
    }
    losses
}
