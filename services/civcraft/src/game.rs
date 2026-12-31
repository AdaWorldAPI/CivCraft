//! CivCraft as a [`World`]: games on tiny maps, one after the other. Why a city was lost takes
//! minutes to find out late in a game, so that happens beside it, and the loss is told twice.

use border_recipes::registry;
use civcraft_mapgen::{MapSize, world_setup::WorldSetup};
use civcraft_sim::agent_api::AgentId;
use civcraft_sim::scenario::Simulation;
use decision_finder::judge::{kept, lanes};
use decision_finder::lane::Order;
use decision_finder::{Case, Loss, Options, Tried, Watch};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, channel, sync_channel};
use std::time::{SystemTime, UNIX_EPOCH};
use world_host::{Moment, World};

/// Whose cities are watched, and who plays them.
const SEAT: usize = 1;
const PLAYER: &str = "sonata-recipes";

/// Losses that wait to be looked into. Of a loss that comes when it is full, nobody learns why.
const WAITING: usize = 8;

pub struct Game {
    watch: Watch,
    options: Options,
    id: AgentId,
    save: Option<PathBuf>,
    /// The number of the last moment.
    told: u32,
    /// Losses to look into, each with its moment as it was first told, and what came of them.
    open: SyncSender<(Moment, Case)>,
    settled: Receiver<Moment>,
}

/// Looks into one loss after the other on a thread of its own.
fn finder() -> (SyncSender<(Moment, Case)>, Receiver<Moment>) {
    let (open, cases) = sync_channel::<(Moment, Case)>(WAITING);
    let (tell, settled) = channel();
    std::thread::spawn(move || {
        let mut pool = lanes();
        for (mut moment, case) in cases {
            moment.text = format!("{} {}", moment.text, why(&case.settle(&mut pool)));
            if tell.send(moment).is_err() {
                return;
            }
        }
    });
    (open, settled)
}

fn seconds() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs())
}

/// A new game, in which every other nation follows the game's own rules.
pub fn new_game(seed: u64) -> Result<Simulation, String> {
    let mut game = Simulation::new(WorldSetup::default_for(MapSize::Tiny).generate(seed));
    game.enable_all_civilizations_as_ai();
    game.attach_agents(registry()).map_err(|e| e.to_string())?;
    let player = registry()
        .by_name(PLAYER)
        .expect("a player of the registry");
    if !game.set_agent_seat(SEAT, player.id) {
        return Err(format!("the map has no seat {SEAT}"));
    }
    game.configure_agent_profile(SEAT, None)?;
    Ok(game)
}

fn order(order: Order) -> &'static str {
    match order {
        Order::Send => "sending a defender",
        Order::Hire => "buying a defender",
        Order::Both => "sending one defender and buying another",
    }
}

/// In how many of the last games of a lane the city was kept.
fn held(tried: &Tried, lane: usize) -> (usize, usize) {
    let games = tried.trials[lane].last().map_or(&[][..], Vec::as_slice);
    (kept(games), games.len())
}

/// Why the city was lost, as far as it is known.
pub fn why(loss: &Loss) -> String {
    let caused = |t: &&Tried| t.verdict.causes().next().is_some();
    if let Some(tried) = loss.tried.iter().find(caused) {
        let lanes = tried.verdict.causes().map(usize::from);
        let best = lanes.max_by_key(|&w| held(tried, w).0).expect("a cause");
        let ((with, games), (without, _)) = (held(tried, best), held(tried, 0));
        return format!(
            "On turn {}, {} would have helped: the city held in {with} of {games} games, and \
             in {without} without it.",
            tried.turn,
            order(tried.orders[best - 1])
        );
    }
    match loss.tried.first() {
        // On the very turn on which it fell.
        Some(tried) if tried.kept_anyway() > 0.5 => {
            let (kept, games) = held(tried, 0);
            format!("That was bad luck: with other dice it held in {kept} of {games} games.")
        }
        Some(_) => "Nothing that was tried clearly helped.".into(),
        None => "Why is not known.".into(),
    }
}

fn what(loss: &Loss, to: Option<&str>) -> String {
    let (city, to) = (&loss.name, to.unwrap_or("another nation"));
    match loss.taken {
        Some((_, true)) => format!("{city} was taken by {to} in a war."),
        Some((_, false)) => format!("{city} went over to {to} in peace."),
        None => format!("{city} was destroyed."),
    }
}

impl Game {
    /// Goes on from `save` if there is a game in it.
    pub fn begin(threads: usize, save: Option<PathBuf>) -> Result<Self, String> {
        let options = Options {
            turns: 0,
            back: 8,
            threads,
            seed: seconds(),
            null: false,
        };
        let kept = save
            .as_deref()
            .filter(|path| path.exists())
            .and_then(|path| {
                // An old or broken save is no reason not to play.
                let loaded = decision_finder::load(path, SEAT, Some(PLAYER));
                loaded
                    .inspect_err(|e| eprintln!("{e}; a new game begins"))
                    .ok()
            });
        let game = match kept {
            Some((game, _)) => {
                println!("The game goes on at turn {}.", game.turn());
                game
            }
            None => {
                let kept = if save.is_some() { "is" } else { "is not" };
                println!("A new game begins. It {kept} saved.");
                new_game(seconds())?
            }
        };
        let id = registry()
            .by_name(PLAYER)
            .expect("a player of the registry")
            .id;
        let (open, settled) = finder();
        Ok(Self {
            open,
            settled,
            watch: Watch::new(game, (SEAT, id), options.clone())?,
            options,
            id,
            save,
            told: 0,
        })
    }

    fn name(&self, seat: usize) -> String {
        let player = self.watch.game().players().get(seat);
        player.map_or_else(|| format!("nation {seat}"), |p| p.name.clone())
    }
}

impl World for Game {
    fn step(&mut self, tells: &mut dyn FnMut(Moment)) {
        if let Some((how, winner)) = self.watch.game().game_result() {
            self.told += 1;
            let winner = winner.map_or("nobody".into(), |seat| self.name(seat));
            tells(Moment {
                number: self.told,
                turn: self.watch.game().turn().unsigned_abs(),
                text: format!("The game is over ({how:?}), won by {winner}. A new one begins."),
            });
            let game = new_game(seconds()).expect("a map like the first");
            self.watch = Watch::new(game, (SEAT, self.id), self.options.clone())
                .expect("the player of the first game");
        }
        let names: Vec<String> = (0..self.watch.game().civilization_count())
            .map(|seat| self.name(seat))
            .collect();
        for case in self.watch.turn() {
            self.told += 1;
            let loss = case.loss();
            let to = loss.taken.and_then(|(seat, _)| names.get(seat));
            let moment = Moment {
                number: self.told,
                turn: loss.turn,
                text: what(loss, to.map(String::as_str)),
            };
            tells(moment.clone());
            match self.open.try_send((moment, case)) {
                Ok(()) | Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => panic!("the finder has stopped"),
            }
        }
        loop {
            match self.settled.try_recv() {
                Ok(moment) => tells(moment),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => panic!("the finder has stopped"),
            }
        }
        if let Some(path) = &self.save
            && let Err(e) = self.watch.game().save_campaign(path)
        {
            eprintln!("cannot save to {}: {e}", path.display());
        }
    }

    fn stands(&self) -> String {
        let game = self.watch.game();
        let mut text = format!("CivCraft, turn {}\n", game.turn());
        for seat in 0..game.civilization_count() {
            let cities = game.cities_owned_by(seat).count();
            let ours = if seat == SEAT {
                ", played with lance-graph"
            } else {
                ""
            };
            text.push_str(&format!("{}, cities: {cities}{ours}\n", self.name(seat)));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use civcraft_sim::agent_api::CityId;
    use decision_finder::judge::{GAMES, Trials, judge, lanes};

    fn games(kept: usize) -> Trials {
        GAMES
            .map(|n| (0..n).map(|i| i < kept * n / 32).collect())
            .into()
    }

    /// Rome, lost on turn 40, with one turn tried: so many of 32 games kept it as it was
    /// played, and with a defender bought.
    fn loss(played: usize, bought: usize) -> Loss {
        let trials = vec![games(played), games(bought)];
        let verdict = judge(&mut lanes(), &trials[0], &trials[1..]);
        Loss {
            city: CityId::new(1),
            name: "Rome".into(),
            turn: 40,
            taken: Some((2, true)),
            tried: vec![Tried {
                turn: 39,
                in_sight: 2,
                orders: vec![Order::Hire],
                trials,
                verdict,
            }],
        }
    }

    #[test]
    fn a_reason_is_only_given_when_there_is_one() {
        assert_eq!(
            why(&loss(4, 24)),
            "On turn 39, buying a defender would have helped: the city held in 72 of 96 games, \
             and in 12 without it."
        );
        assert!(why(&loss(24, 24)).starts_with("That was bad luck: with other dice it held in 72"));
        assert_eq!(why(&loss(4, 5)), "Nothing that was tried clearly helped.");
        let untried = Loss {
            tried: Vec::new(),
            ..loss(4, 5)
        };
        assert_eq!(why(&untried), "Why is not known.");
        assert_eq!(
            what(&untried, Some("Carthage")),
            "Rome was taken by Carthage in a war."
        );
    }

    #[test]
    fn a_restart_goes_on_from_the_save_and_a_broken_one_starts_anew() {
        let path = std::env::temp_dir().join(format!("civcraft-service-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let turn = |game: &Game| game.watch.game().turn();
        let mut game = Game::begin(1, Some(path.clone())).unwrap();
        let first = turn(&game);
        for _ in 0..3 {
            game.step(&mut |_| {});
        }
        assert_eq!(turn(&game), first + 3);
        assert!(game.stands().contains("played with lance-graph"));
        let again = Game::begin(1, Some(path.clone())).unwrap();
        assert_eq!(turn(&again), first + 3);
        assert_eq!(again.watch.game().seat_agent_name(SEAT), Some(PLAYER));

        std::fs::write(&path, b"no game").unwrap();
        assert_eq!(turn(&Game::begin(1, Some(path.clone())).unwrap()), first);
        std::fs::remove_file(path).unwrap();
    }
}
