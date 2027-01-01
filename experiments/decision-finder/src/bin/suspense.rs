//! `suspense SAVE [--turns N] [--losses]`: moments in which the fate of a city is open, for a test of
//! suspense in the sense of Ely, Frankel and Kamenica (2015): how far the next thing seen is
//! expected to move what is believed.
//!
//! People cannot be asked twice, but a game can be played on from the same moment as often as
//! one likes. So what somebody would expect from a few games stands beside what really happens
//! to the chances. Fixed before the first result:
//!
//! - **A moment** is the first in a save, looked for every five turns, in which foreign
//!   soldiers are in sight of one of our cities and it is neither kept nor lost in all of 16
//!   games. The city with the most of them in sight counts.
//! - **The question** is whether the city is ours [`LATER`] turns on.
//! - **What is seen** on the next turn is how many foreign soldiers are in sight of it, in
//!   four steps, whether it has fewer defenders than before, or that it is lost.
//! - All games after the first 16 have other dice.
//!
//! With `--losses` the moments are another series: one and three turns before every turn on which
//! we really lost a city, for that city, whatever was in sight and however open it was.
//!
//! It prints one moment a line, parts separated by tabs: save, turn, city, soldiers in sight,
//! then games as `seen:kept` of 64 and of 256, then 32 next turns as `seen:kept of 24`.

use civcraft_sim::agent_api::CityId;
use civcraft_sim::scenario::{Simulation, fixtures::WorldBuilder};
use decision_finder::{NEAR, lane, load, spread};
use std::path::Path;

const LATER: u32 = 8;
const FIRST: u64 = 16;
const GAMES: [u64; 2] = [64, 256];
const NEXT: u64 = 32;
const ENDS: u64 = 24;
const SEAT: usize = 1;

fn with_dice(from: &Simulation, label: [u64; 3]) -> Simulation {
    let mut game = from.clone();
    let seed = label.into_iter().fold(3, |s, part| spread(s ^ part));
    WorldBuilder::new(&mut game).random_seed(seed as u32);
    game
}

fn soldiers(game: &Simulation, city: CityId, ours: bool) -> usize {
    let Some(at) = game.city_by_id(city).map(|c| (c.x, c.y)) else {
        return 0;
    };
    let near = if ours { 0 } else { NEAR };
    let counts = |u: &&civcraft_sim::scenario::Unit| {
        (u.owner == SEAT) == ours
            && u.kind.is_military()
            && game.map_distance(u.x, u.y, at.0, at.1) <= near
            && game.unit_visible_to(SEAT, u)
    };
    game.units().iter().filter(counts).count()
}

fn ours(game: &Simulation, city: CityId) -> bool {
    game.city_by_id(city).is_some_and(|c| c.owner == SEAT)
}

struct Moment<'a> {
    game: &'a Simulation,
    city: CityId,
    defenders: usize,
}

impl Moment<'_> {
    /// What is seen on the next turn: 0 for a lost city, else 1 to 8.
    fn seen(&self, next: &Simulation) -> usize {
        if !ours(next, self.city) {
            return 0;
        }
        let step = match soldiers(next, self.city, false) {
            0 => 0,
            1..=2 => 1,
            3..=5 => 2,
            _ => 3,
        };
        1 + step + 4 * usize::from(soldiers(next, self.city, true) < self.defenders)
    }

    fn kept(&self, mut game: Simulation, turns: u32) -> bool {
        for _ in 0..turns {
            game.simulate_turn();
        }
        ours(&game, self.city)
    }

    fn tell(&self, save: &str) {
        let show = |games: Vec<(usize, bool)>| {
            let each = games.iter().map(|(j, k)| format!("{j}:{}", u8::from(*k)));
            each.collect::<Vec<_>>().join(" ")
        };
        let next = (0..NEXT).map(|m| {
            let mut next = with_dice(self.game, [3, m, 0]);
            next.simulate_turn();
            let ends = |k| self.kept(with_dice(&next, [3, m, k + 1]), LATER - 1);
            format!(
                "{}:{}",
                self.seen(&next),
                (0..ENDS).filter(|&k| ends(k)).count()
            )
        });
        let next = next.collect::<Vec<_>>().join(" ");
        println!(
            "{save}\t{}\t{}\t{}\t{}\t{}\t{next}",
            self.game.turn(),
            self.city.get(),
            soldiers(self.game, self.city, false),
            show(self.games(1, GAMES[0])),
            show(self.games(2, GAMES[1])),
        );
    }

    fn games(&self, run: u64, n: u64) -> Vec<(usize, bool)> {
        let play = |at| {
            let mut game = with_dice(self.game, [run, at, 0]);
            game.simulate_turn();
            (self.seen(&game), self.kept(game, LATER - 1))
        };
        (0..n).map(play).collect()
    }
}

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let losses = args.iter().position(|a| a == "--losses");
    let losses = losses.map(|at| args.remove(at)).is_some();
    let (save, turns) = match &args[..] {
        [save] => (save, 100),
        [save, name, n] if name == "--turns" => {
            (save, n.parse().map_err(|_| "--turns needs a number")?)
        }
        _ => return Err("SAVE [--turns N] [--losses]".to_owned()),
    };
    let (mut game, id) = load(Path::new(save), SEAT, None)?;
    let (registry, _) = lane::registry(id, None).ok_or("no player to repeat")?;
    game.attach_agents(registry).map_err(|e| e.to_string())?;
    let name = Path::new(save).file_stem().unwrap_or_default();
    if losses {
        let mut past: Vec<Simulation> = Vec::new();
        for _ in 0..turns {
            past.push(game.clone());
            game.simulate_turn();
            let held = past.last().expect("just pushed").cities_owned_by(SEAT);
            let lost: Vec<CityId> = held.map(|c| c.id).filter(|&c| !ours(&game, c)).collect();
            for city in lost {
                // The last copy is the turn of the loss itself.
                for before in [1, 3] {
                    let at = past.len().checked_sub(before + 1);
                    let Some(game) = at.map(|at| &past[at]).filter(|g| ours(g, city)) else {
                        continue;
                    };
                    let defenders = soldiers(game, city, true);
                    Moment {
                        game,
                        city,
                        defenders,
                    }
                    .tell(&name.to_string_lossy());
                }
            }
            if past.len() > 4 {
                past.remove(0);
            }
        }
        return Ok(());
    }
    for turn in 0..turns {
        let threatened = game
            .cities_owned_by(SEAT)
            .map(|c| (soldiers(&game, c.id, false), c.id));
        let most = threatened.max_by_key(|&(n, id)| (n, std::cmp::Reverse(id.get())));
        if turn % 5 == 0
            && let Some((1.., city)) = most
        {
            let defenders = soldiers(&game, city, true);
            let moment = Moment {
                game: &game,
                city,
                defenders,
            };
            let first = moment.games(0, FIRST);
            let kept = first.iter().filter(|g| g.1).count() as u64;
            if (1..FIRST).contains(&kept) {
                moment.tell(&name.to_string_lossy());
                return Ok(());
            }
        }
        game.simulate_turn();
    }
    Ok(())
}
