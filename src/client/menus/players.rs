//! Who plays on this computer. Each player has a folder of their own, `players/NAME`, with
//! their saves, settings, last world, Ada's page and the list of their games. Whoever does not
//! want a profile plays without one, and everything stays beside the program as ever.
//!
//! A profile keeps people apart, it does not lock anybody out: there is no password, and the
//! folder can be copied to another computer. The game holds no key either. Whether Ada knows a
//! player is settled on her page, with a key that the browser keeps.

use std::io;
use std::path::{Path, PathBuf};

use super::saves::{NAME_LIMIT, clean};
use super::{
    BLACK, Color, Game, KeyCode, Rect, UiAction, clear_background, draw_line, draw_rectangle_lines,
    draw_text, fit_text, get_char_pressed, is_key_pressed, measure_cached,
};
use crate::client::ui::screen_origin;

const PLAYERS: &str = "players";
/// The name of whoever played last, in the folder of players.
const LAST: &str = "last.txt";
const GAMES: &str = "games.txt";
const LONGEST: usize = 24;
const _: () = assert!(LONGEST < NAME_LIMIT);
/// Players and games on the screen at once.
const ROWS: usize = 10;

/// One player's place on the disk, or the one beside the program for nobody in particular.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Player {
    /// The folder that holds `players`.
    root: PathBuf,
    name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Open,
    Won,
    Lost,
}

/// How each is written down.
const STATES: [(State, &str); 3] = [
    (State::Open, "open"),
    (State::Won, "won"),
    (State::Lost, "lost"),
];

/// A game of a player, as it last stood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::client) struct Played {
    /// Which world it is.
    seed: u64,
    turn: i32,
    state: State,
    nation: String,
    date: String,
}

impl Player {
    /// Whoever played last, or nobody.
    pub(crate) fn last(root: &Path) -> Self {
        let name = std::fs::read_to_string(root.join(PLAYERS).join(LAST)).unwrap_or_default();
        Self {
            root: root.to_owned(),
            name: folder_name(&name)
                .filter(|name| *name == name.trim() && root.join(PLAYERS).join(name).is_dir()),
        }
    }

    /// The same place for whoever has no profile.
    pub(in crate::client) fn without_profile(&self) -> Self {
        Self {
            name: None,
            ..self.clone()
        }
    }

    pub(in crate::client) fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Where this player's `file` is.
    pub(crate) fn path(&self, file: &str) -> PathBuf {
        match &self.name {
            Some(name) => self.root.join(PLAYERS).join(name).join(file),
            None => self.root.join(file),
        }
    }

    /// Every player here, by name.
    fn all(&self) -> Vec<String> {
        let Ok(files) = std::fs::read_dir(self.root.join(PLAYERS)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = files
            .flatten()
            .filter(|file| file.path().is_dir())
            .filter_map(|file| file.file_name().into_string().ok())
            .filter(|name| folder_name(name).as_ref() == Some(name))
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names
    }

    /// Plays as `name` from now on, who is made if they are new, or without a profile.
    fn become_player(&mut self, name: Option<&str>) -> io::Result<()> {
        let players = self.root.join(PLAYERS);
        let name = match name {
            Some(name) => {
                let typed = folder_name(name).ok_or(io::ErrorKind::InvalidInput)?;
                // Some disks take "livia" and "Livia" for one folder.
                let known = self.all().into_iter();
                let name = known
                    .into_iter()
                    .find(|known| known.to_lowercase() == typed.to_lowercase())
                    .unwrap_or(typed);
                std::fs::create_dir_all(players.join(&name))?;
                Some(name)
            }
            None => None,
        };
        if players.is_dir() {
            std::fs::write(players.join(LAST), name.as_deref().unwrap_or_default())?;
        }
        self.name = name;
        Ok(())
    }

    /// The games of this player, the last one first.
    fn games(&self) -> Vec<Played> {
        if self.name.is_none() {
            return Vec::new();
        }
        let text = std::fs::read_to_string(self.path(GAMES)).unwrap_or_default();
        text.lines().filter_map(Played::read).collect()
    }

    /// Keeps how `game` stands. Nothing is kept of somebody without a profile.
    fn remember(&self, game: Played) -> io::Result<()> {
        if self.name.is_none() {
            return Ok(());
        }
        let mut games = self.games();
        // The end of a game is noted again when the player leaves it.
        if games.first() == Some(&game) {
            return Ok(());
        }
        // A finished game stays when its world is played again.
        games.retain(|known| {
            known.seed != game.seed || known.nation != game.nation || known.state != State::Open
        });
        games.insert(0, game);
        let text: String = games.iter().map(Played::line).collect();
        let path = self.path(GAMES);
        let written = path.with_extension("tmp");
        std::fs::write(&written, text)?;
        std::fs::rename(written, path)
    }
}

/// `typed` as the name of a folder that every system takes.
fn folder_name(typed: &str) -> Option<String> {
    let name: String = clean(typed).chars().take(LONGEST).collect();
    let name = name.trim_end_matches(['.', ' ']);
    let stem = name.split('.').next()?.trim_end().to_uppercase();
    // Windows keeps these for itself.
    let taken = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem
            .strip_prefix("COM")
            .or(stem.strip_prefix("LPT"))
            .is_some_and(|port| port.chars().count() == 1);
    (!name.is_empty() && !taken && !name.eq_ignore_ascii_case(LAST)).then(|| name.to_owned())
}

impl State {
    fn word(self) -> &'static str {
        STATES[self as usize].1
    }
}

impl Played {
    fn line(&self) -> String {
        let state = self.state.word();
        format!(
            "{}\t{}\t{state}\t{}\t{}\n",
            self.seed, self.turn, self.nation, self.date
        )
    }

    fn read(line: &str) -> Option<Self> {
        let mut parts = line.split('\t');
        let mut part = || parts.next();
        Some(Self {
            seed: part()?.parse().ok()?,
            turn: part()?.parse().ok()?,
            state: {
                let word = part()?;
                STATES.iter().find(|(_, known)| *known == word)?.0
            },
            nation: part()?.to_owned(),
            date: part()?.to_owned(),
        })
    }
}

impl Game {
    /// Writes down for the player how this game stands.
    pub(crate) fn remember_game(&mut self) {
        if self.shell.player.name.is_none() {
            return;
        }
        let word = |text: String| text.replace(['\t', '\n', '\r'], " ");
        let game = Played {
            seed: self.sim.world_seed(),
            turn: self.sim.turn_view(),
            state: match self.sim.verdict_view() {
                Some(verdict) if verdict.won => State::Won,
                Some(_) => State::Lost,
                None => State::Open,
            },
            nation: word(self.sim.nation_name(super::HUMAN)),
            date: word(self.sim.save_summary().date),
        };
        if let Err(error) = self.shell.player.remember(game) {
            self.notify_important(format!("Could not note this game for you. {error}"));
        }
    }
}

pub(super) const SAVED: Color = Color::new(0.22, 1.0, 0.08, 1.0);
const INACTIVE: Color = Color::new(0.78, 0.78, 0.78, 1.0);
pub(super) const RECOMMENDED: Color = Color::new(0.18, 0.9, 1.0, 1.0);
const RULE: Color = Color::new(0.16, 0.16, 0.16, 1.0);

/// The screen that shows who plays here. Green is saved and playing, grey is not, and cyan is
/// what would be good to do.
pub(in crate::client) struct PlayersScreen {
    names: Vec<String>,
    /// The games of each, and of those without a profile none.
    games: Vec<Vec<Played>>,
    first: usize,
    /// The name being typed, while it is.
    typing: Option<String>,
    trouble: String,
}

impl PlayersScreen {
    pub(in crate::client) fn open(player: &Player) -> Self {
        let names = player.all();
        let games = names
            .iter()
            .map(|name| {
                let of = Player {
                    name: Some(name.clone()),
                    ..player.clone()
                };
                of.games()
            })
            .collect();
        while get_char_pressed().is_some() {}
        Self {
            names,
            games,
            first: 0,
            typing: None,
            trouble: String::new(),
        }
    }

    /// This frame's typing and keys, as what they ask for.
    pub(in crate::client) fn read_keys(&mut self) -> Option<UiAction> {
        while let Some(key) = get_char_pressed() {
            self.type_char(key);
        }
        if is_key_pressed(KeyCode::Backspace)
            && let Some(name) = &mut self.typing
        {
            name.pop();
        }
        if is_key_pressed(KeyCode::Escape) {
            return Some(UiAction::PlayersClose);
        }
        (is_key_pressed(KeyCode::Enter) && self.typing.is_some()).then_some(UiAction::PlayersNew)
    }

    fn type_char(&mut self, key: char) {
        if let Some(name) = &mut self.typing
            && !key.is_control()
            && name.chars().count() < LONGEST
        {
            name.push(key);
            self.trouble.clear();
        }
    }

    /// Does what was asked for. True once the screen is done with.
    pub(in crate::client) fn apply(&mut self, action: &UiAction, player: &mut Player) -> bool {
        let name = match action {
            UiAction::PlayersPick(index) => match self.names.get(*index) {
                Some(name) => Some(name.clone()),
                None => return false,
            },
            UiAction::PlayersNobody => None,
            UiAction::PlayersNew => match &self.typing {
                Some(name) if folder_name(name).is_some() => Some(name.clone()),
                Some(name) => {
                    if !name.is_empty() {
                        "This name does not work here. Please take another."
                            .clone_into(&mut self.trouble);
                    }
                    return false;
                }
                None => {
                    self.typing = Some(String::new());
                    return false;
                }
            },
            UiAction::PlayersMore => {
                self.first += ROWS;
                if self.first >= self.names.len() {
                    self.first = 0;
                }
                return false;
            }
            // Back one step.
            UiAction::PlayersClose => return self.typing.take().is_none(),
            _ => return false,
        };
        match player.become_player(name.as_deref()) {
            Ok(()) => true,
            Err(error) => {
                self.trouble = format!("This did not work. {error}");
                false
            }
        }
    }

    pub(in crate::client) fn draw(&self, player: &Player) -> Vec<(Rect, UiAction)> {
        clear_background(BLACK);
        let at = screen_origin();
        let (left, right) = (at.x + 60.0, at.x + 560.0);
        let mut actions = Vec::new();
        draw_text("WHO IS PLAYING?", left, at.y + 70.0, 26.0, SAVED);
        draw_text("GAMES", right, at.y + 70.0, 26.0, SAVED);
        let mut y = at.y + 100.0;
        let mut row = |mark: &str, words: &str, state: &str, color, action| {
            draw_text(mark, left, y + 27.0, 20.0, color);
            draw_text(
                fit_text(words, 20.0, 230.0),
                left + 30.0,
                y + 27.0,
                20.0,
                color,
            );
            draw_text(state, left + 275.0, y + 27.0, 17.0, color);
            draw_line(left, y + 40.0, left + 450.0, y + 40.0, 1.0, RULE);
            actions.push((Rect::new(left, y, 450.0, 40.0), action));
            y += 42.0;
        };
        let shown = self.names.iter().enumerate().skip(self.first).take(ROWS);
        for (index, name) in shown {
            let playing = player.name() == Some(name);
            let (mark, color) = if playing {
                ("*", SAVED)
            } else {
                ("-", INACTIVE)
            };
            let state = match (playing, self.games[index].len()) {
                (true, _) => "playing, saved".to_owned(),
                (false, 1) => "saved, 1 game".to_owned(),
                (false, games) => format!("saved, {games} games"),
            };
            row(mark, name, &state, color, UiAction::PlayersPick(index));
        }
        if self.names.len() > ROWS {
            row("-", "More players", "", INACTIVE, UiAction::PlayersMore);
        }
        match &self.typing {
            Some(name) => row(
                "+",
                &format!("{name}_"),
                "Enter saves",
                RECOMMENDED,
                UiAction::PlayersNew,
            ),
            None if self.names.is_empty() => {
                row(
                    "+",
                    "Save a profile",
                    "recommended",
                    RECOMMENDED,
                    UiAction::PlayersNew,
                );
            }
            None => row("+", "New player", "", INACTIVE, UiAction::PlayersNew),
        }
        let (mark, color, state) = match player.name() {
            Some(_) => ("-", INACTIVE, ""),
            None => ("*", INACTIVE, "playing, no list"),
        };
        row(
            mark,
            "Without a profile",
            state,
            color,
            UiAction::PlayersNobody,
        );
        draw_text(&self.trouble, left, y + 30.0, 17.0, RECOMMENDED);

        let picked = self
            .names
            .iter()
            .position(|name| player.name() == Some(name));
        let games = picked.map_or(&[][..], |index| &self.games[index]);
        for (place, game) in games.iter().take(ROWS).enumerate() {
            let y = at.y + 127.0 + place as f32 * 42.0;
            let open = game.state == State::Open;
            let color = if open { SAVED } else { INACTIVE };
            let end = match game.state {
                State::Open => String::new(),
                state => format!("{} on ", state.word()),
            };
            let words = format!("{}, {end}turn {}, {}", game.nation, game.turn, game.date);
            draw_text(fit_text(&words, 18.0, 400.0), right, y, 18.0, color);
        }
        if games.is_empty() {
            let words = match player.name() {
                Some(_) => "None yet. The first turn puts one here.",
                None => "They are listed for players with a profile.",
            };
            draw_text(words, right, at.y + 127.0, 18.0, INACTIVE);
        }

        let close = Rect::new(left, at.y + 690.0, 110.0, 36.0);
        draw_rectangle_lines(close.x, close.y, close.w, close.h, 2.0, INACTIVE);
        let width = measure_cached("Back", 20).width;
        draw_text(
            "Back",
            close.center().x - width * 0.5,
            close.y + 24.0,
            20.0,
            INACTIVE,
        );
        actions.push((close, UiAction::PlayersClose));
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Simulation;

    fn root(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("civcraft-players-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn game(seed: u64, turn: i32, state: State) -> Played {
        Played {
            seed,
            turn,
            state,
            nation: "Rome".into(),
            date: "1250 AD".into(),
        }
    }

    #[test]
    fn a_player_comes_back_with_their_own_things() {
        let root = root("back");
        let mut player = Player::last(&root);
        assert_eq!(player.path("saves"), root.join("saves"), "nobody: as ever");
        player.become_player(None).unwrap();
        assert!(!root.join(PLAYERS).exists(), "no profile, no folder");
        player.become_player(Some("Livia")).unwrap();
        assert_eq!(player.path("saves"), root.join("players/Livia/saves"));
        player.become_player(Some("Marc")).unwrap();
        player.become_player(Some("livia")).unwrap();
        assert_eq!(player.name(), Some("Livia"), "the same one");
        assert_eq!(player.all(), ["Livia", "Marc"]);
        assert_eq!(Player::last(&root), player);
        player.become_player(None).unwrap();
        assert_eq!(Player::last(&root).name(), None);
        // A folder that is gone keeps nobody out.
        player.become_player(Some("Marc")).unwrap();
        std::fs::remove_dir_all(root.join("players/Marc")).unwrap();
        assert_eq!(Player::last(&root).name(), None);
    }

    #[test]
    fn a_name_never_leads_out_of_the_folder() {
        for (typed, folder) in [
            ("  Livia ", Some("Livia")),
            ("../../etc", Some("etc")),
            ("Jürgen. ", Some("Jürgen")),
            ("..", None),
            ("", None),
            ("con", None),
            ("Com1", None),
            ("aux.txt", None),
            ("Conrad", Some("Conrad")),
            ("last.txt", None),
        ] {
            assert_eq!(folder_name(typed).as_deref(), folder, "{typed}");
        }
        let root = root("out");
        std::fs::create_dir_all(root.join(PLAYERS)).unwrap();
        std::fs::write(root.join(PLAYERS).join(LAST), "../..").unwrap();
        assert_eq!(Player::last(&root).name(), None);
    }

    #[test]
    fn a_game_is_listed_once_and_its_end_stays() {
        let root = root("games");
        let mut player = Player::last(&root);
        player.remember(game(1, 5, State::Open)).unwrap();
        assert!(!root.join(GAMES).exists(), "nothing of nobody");
        player.become_player(Some("Livia")).unwrap();
        for next in [
            game(1, 5, State::Open),
            game(2, 9, State::Open),
            game(1, 6, State::Won),
            game(1, 6, State::Won),
        ] {
            player.remember(next).unwrap();
        }
        assert_eq!(
            player.games(),
            [game(1, 6, State::Won), game(2, 9, State::Open)]
        );
        player.remember(game(1, 1, State::Open)).unwrap();
        assert_eq!(
            player.games(),
            [
                game(1, 1, State::Open),
                game(1, 6, State::Won),
                game(2, 9, State::Open)
            ]
        );
        for (place, (state, _)) in STATES.iter().enumerate() {
            assert_eq!(*state as usize, place);
            assert_eq!(
                Played::read(game(1, 2, *state).line().trim_end()),
                Some(game(1, 2, *state))
            );
        }
        // The world played again, past the turn of the win and to another one.
        for next in [
            game(1, 6, State::Open),
            game(1, 7, State::Open),
            game(1, 6, State::Won),
            game(1, 6, State::Won),
        ] {
            player.remember(next).unwrap();
        }
        assert_eq!(
            player.games(),
            [
                game(1, 6, State::Won),
                game(1, 6, State::Won),
                game(2, 9, State::Open)
            ],
            "both wins, each once"
        );
        player.become_player(Some("Marc")).unwrap();
        assert!(player.games().is_empty(), "another player's are not theirs");
    }

    #[test]
    fn a_turn_is_noted_for_who_plays() {
        let root = root("turn");
        let mut game = Game::new(Simulation::new(crate::test_support::seeded_map()));
        game.remember_game();
        game.shell.player = Player::last(&root);
        game.shell.player.become_player(Some("Livia")).unwrap();
        game.remember_game();
        let games = game.shell.player.games();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].turn, game.sim.turn_view());
        assert_eq!(games[0].state, State::Open);
        assert_eq!(
            game.autosave_path().parent(),
            Some(root.join("players/Livia/saves").as_path())
        );
    }
}
