//! An Easter egg: when something happens to us that matters, Ada says a word about it in the
//! corner of the map and offers to talk. The link opens her page in the browser, and she knows
//! what happened.
//!
//! Whoever clicks is a visitor: what the link tells her is for that one talk. A player who
//! wants her to remember them asks her for it on her page, never here, and the game does not
//! know of it. The link holds no name of a person.
//!
//! She only comes if the file `civcraft-ada.txt` beside the player's preferences holds the address of
//! her page: `https://ada.example.org/`, or with a player's own key `…/#key=…`, and then it is
//! their Ada who opens. Nothing leaves the game before the link is clicked.
//! What the click hands over stands in the part of the address after `#`, which a browser
//! sends to no server; it goes to the page alone.
//!
//! # What the link holds
//!
//! `#game=` and these bytes in base64url:
//!
//! | bytes | |
//! | --- | --- |
//! | 1 | 1, the version |
//! | 2 | the class of the events in OGAR, `0x1B01`, low byte first |
//! | 2 | the turn, low byte first |
//! | 1, then each name | how many names; a name is its length in one byte and its UTF-8 |
//! | 1, then 5 for each fact | how many facts, the oldest first |
//!
//! A fact is the event by its position in that class, who did it and what it happened to, both
//! by their position among the names (255: we do not know), and its turn, low byte first. The
//! first name is our nation. Only what the player was told is in there.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use super::city_notices::CityState;
use super::hud::draw_hud_card;
use super::{
    Color, GOLD, Game, HUD_MARGIN, HUMAN, Overlay, Pact, Player, Rect, UiAction, WHITE, draw_line,
    draw_text, fit_text, measure_cached, screen_width,
};
use crate::paths::ADA_PATH;
use crate::sim::CityId;

/// CivCraft's class in OGAR.
const CIVCRAFT: u16 = 0x1B01;
const UNKNOWN: u8 = 255;

/// What she takes note of, by the position in the class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Event {
    CityLostInWar = 0,
    CityLeftInPeace = 1,
    CityDestroyed = 2,
    WonderFinished = 5,
    WarDeclared = 7,
    PeaceMade = 8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Fact {
    event: Event,
    /// The other nation, if there is one and we know it.
    who: Option<String>,
    /// The city, the wonder or the nation it is about.
    what: String,
    turn: u16,
}

/// Facts that a link holds at most.
const FACTS: usize = 12;
const LONGEST_NAME: usize = 40;
/// Turns she stays away after she was there.
const AWAY: i32 = 15;
/// Seconds until she offers to talk.
const PAUSE: f64 = 4.0;

const LINK: Color = Color::new(0.55, 0.78, 1.0, 1.0);

#[derive(Default)]
pub(crate) struct Ada {
    /// Her page. Without it she does not come.
    page: Option<String>,
    facts: VecDeque<Fact>,
    /// Whom we were at war with at the last look, by nation; unset until the first.
    wars: Option<BTreeMap<usize, bool>>,
    /// What she says now, and when it first stood there.
    says: Option<(String, Option<f64>)>,
    /// The first turn on which she may come again.
    back: i32,
    /// The player closed her words; she does not come again in this game.
    unwanted: bool,
}

impl Ada {
    /// With the address that `player` has, or else the one for everybody here. One with a key
    /// opens somebody's own Ada, so it is never anybody else's.
    pub(crate) fn of(player: &Player) -> Self {
        let read = |path: &Path| {
            let text = std::fs::read_to_string(path).ok()?;
            text.lines().find_map(page)
        };
        let everybody = || {
            let nobody = player.without_profile().path(ADA_PATH);
            read(&nobody).filter(|page| !page.contains('#'))
        };
        Self {
            page: read(&player.path(ADA_PATH)).or_else(everybody),
            ..Self::default()
        }
    }

    /// For another game: the same page, and nothing of this one.
    pub(super) fn for_another_game(&self) -> Self {
        Self {
            page: self.page.clone(),
            ..Self::default()
        }
    }

    fn hears(&mut self, facts: Vec<Fact>, turn: i32) {
        if self.page.is_none() {
            return;
        }
        // The worst of a turn is what she speaks of.
        let first = facts.iter().min_by_key(|fact| fact.event as u8).map(line);
        for fact in facts {
            if self.facts.len() == FACTS {
                self.facts.pop_front();
            }
            self.facts.push_back(fact);
        }
        if let Some(first) = first
            && !self.unwanted
            && self.says.is_none()
            && turn >= self.back
        {
            self.says = Some((first, None));
            self.back = turn + AWAY;
        } else if turn > self.back - AWAY {
            // She was there for a turn.
            self.says = None;
        }
    }

    /// Where the link goes.
    fn link(&self, nation: &str, turn: i32) -> Option<String> {
        let page = self.page.as_deref()?;
        // A player with a key of their own may have it in the address. The page takes the
        // first value that looks like one, so ours comes last.
        let join = if page.contains('#') { '&' } else { '#' };
        let context = base64url(&context(nation, turn, &self.facts));
        Some(format!("{page}{join}game={context}"))
    }
}

/// The address in a line of the file, if it is one that may be opened.
fn page(line: &str) -> Option<String> {
    let line = line.trim();
    let rest = line.strip_prefix("https://")?;
    let sound = rest.starts_with(|c: char| c.is_ascii_alphanumeric())
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._~:/?#=&%+@".contains(c));
    sound.then(|| line.to_owned())
}

fn line(fact: &Fact) -> String {
    let what = &fact.what;
    let who = fact.who.as_deref().unwrap_or("somebody");
    match fact.event {
        Event::CityLostInWar => format!("I saw {what} fall. {who} will not give it back."),
        Event::CityLeftInPeace => format!("{what} just walked over to {who}? Without a fight?"),
        Event::CityDestroyed => format!("{what} is gone. I'm sorry."),
        Event::WonderFinished => format!("{what}! I have been watching that one grow."),
        Event::WarDeclared => format!("So it is war with {what}."),
        Event::PeaceMade => format!("Peace with {what}. That took something."),
    }
}

fn context(nation: &str, turn: i32, facts: &VecDeque<Fact>) -> Vec<u8> {
    let mut names = vec![nation];
    let mut place = |name| {
        let at = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        });
        // Twelve facts have 25 names at most.
        at as u8
    };
    let mut told = vec![facts.len() as u8];
    for fact in facts {
        let who = fact.who.as_deref().map_or(UNKNOWN, &mut place);
        told.extend([fact.event as u8, who, place(&fact.what)]);
        told.extend(fact.turn.to_le_bytes());
    }
    let mut bytes = vec![1];
    bytes.extend(CIVCRAFT.to_le_bytes());
    bytes.extend(u16::try_from(turn).unwrap_or(0).to_le_bytes());
    bytes.push(names.len() as u8);
    for name in names {
        let end = name.floor_char_boundary(LONGEST_NAME);
        bytes.push(end as u8);
        bytes.extend(&name.as_bytes()[..end]);
    }
    bytes.extend(told);
    bytes
}

fn base64url(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::new();
    for part in bytes.chunks(3) {
        let bits = part
            .iter()
            .enumerate()
            .fold(0, |bits, (i, byte)| bits | u32::from(*byte) << (16 - 8 * i));
        for i in 0..=part.len() {
            text.push(LETTERS[(bits >> (18 - 6 * i)) as usize & 63].into());
        }
    }
    text
}

/// Opens `address`, which [`page`] has checked, in the player's browser.
fn open_in_browser(address: &str) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let (program, first): (_, &[&str]) = if cfg!(target_os = "macos") {
        ("open", &[])
    } else if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else {
        ("xdg-open", &[])
    };
    let mut child = Command::new(program)
        .args(first)
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

fn draw_words(says: &str, offers: bool, top: f32, actions: &mut Vec<(Rect, UiAction)>) {
    const SIZE: f32 = 15.0;
    const OFFER: &str = "1:1 chat with Ada";
    let widest = (screen_width() * 0.5).min(460.0);
    let words = fit_text(says, SIZE, widest - 60.0);
    let name = measure_cached("Ada: ", SIZE as u16).width;
    let width = name + measure_cached(&words, SIZE as u16).width.max(180.0) + 40.0;
    let height = if offers { 50.0 } else { 27.0 };
    let card = Rect::new(screen_width() - HUD_MARGIN - width, top, width, height);
    draw_hud_card(card);
    actions.push((card, UiAction::BlockMapClick));
    let (left, line) = (card.x + 9.0, card.y + 18.0);
    draw_text("Ada: ", left, line, SIZE, GOLD);
    draw_text(&words, left + name, line, SIZE, WHITE);
    let close = Rect::new(card.right() - 23.0, card.y + 3.0, 20.0, 20.0);
    draw_text("x", close.x + 6.0, line - 1.0, SIZE, WHITE);
    actions.push((close, UiAction::DismissAda));
    if offers {
        let (at, line) = (left + name, line + 22.0);
        let link = Rect::new(
            at,
            line - 14.0,
            measure_cached(OFFER, SIZE as u16).width,
            19.0,
        );
        draw_text(OFFER, at, line, SIZE, LINK);
        draw_line(at, line + 3.0, link.right(), line + 3.0, 1.0, LINK);
        actions.push((link, UiAction::TalkToAda));
    }
}

impl Game {
    /// Takes note of what the turn did to us: `before` and `after` are our cities.
    pub(super) fn tell_ada(
        &mut self,
        before: &BTreeMap<CityId, CityState>,
        after: &BTreeMap<CityId, CityState>,
    ) {
        if self.shell.ada.page.is_none() {
            return;
        }
        let turn = self.sim.turn_view();
        let fact = |event, who, what| Fact {
            event,
            who,
            what,
            turn: u16::try_from(turn).unwrap_or(0),
        };
        let mut facts = Vec::new();
        let wars = self.wars_we_know_of();
        let lost: Vec<_> = before
            .iter()
            .filter(|(id, _)| !after.contains_key(id))
            .collect();
        if !lost.is_empty() {
            let cities = self.sim.rendered_city_views();
            for (id, city) in lost {
                let name = city.name.clone();
                if !self.sim.city_exists(*id) {
                    facts.push(fact(Event::CityDestroyed, None, name));
                    continue;
                }
                let taker = cities.iter().find(|c| c.id == *id).map(|c| c.owner);
                let event = match taker.and_then(|owner| wars.get(&owner)) {
                    Some(false) => Event::CityLeftInPeace,
                    _ => Event::CityLostInWar,
                };
                let taker = taker.map(|owner| self.sim.nation_name(owner));
                facts.push(fact(event, taker, name));
            }
        }
        for built in &self.presentation.ceremonies.wonder_splashes {
            facts.push(fact(Event::WonderFinished, None, built.wonder.to_owned()));
        }
        if let Some(knew) = &self.shell.ada.wars {
            for (owner, at_war) in &wars {
                let event = match (knew.get(owner), at_war) {
                    (Some(false), true) => Event::WarDeclared,
                    (Some(true), false) => Event::PeaceMade,
                    _ => continue,
                };
                facts.push(fact(event, None, self.sim.nation_name(*owner)));
            }
        }
        self.shell.ada.wars = Some(wars);
        self.shell.ada.hears(facts, turn);
    }

    /// The nations we have met, and whether we are at war with them.
    fn wars_we_know_of(&self) -> BTreeMap<usize, bool> {
        let rivals = self.sim.diplomacy_overview_view();
        rivals
            .iter()
            .filter_map(|rival| {
                let meeting = self.sim.diplomacy_meeting_view(rival.owner, None)?;
                Some((rival.owner, meeting.pact == Pact::War))
            })
            .collect()
    }

    /// Her words under the messages, while nothing else wants to be looked at.
    pub(super) fn draw_ada(&mut self, top: f32, actions: &mut Vec<(Rect, UiAction)>) {
        let free = self.screens.overlay == Overlay::None
            && !self.turn_busy()
            && !self.presentation.playback.pending();
        let Some((says, since)) = self.shell.ada.says.as_mut().filter(|_| free) else {
            return;
        };
        let now = macroquad::time::get_time();
        let offers = now - *since.get_or_insert(now) > PAUSE;
        draw_words(says, offers, top, actions);
    }

    /// The link was clicked.
    pub(super) fn talk_to_ada(&mut self) {
        let link = self
            .shell
            .ada
            .link(&self.sim.nation_name(HUMAN), self.sim.turn_view());
        self.shell.ada.says = None;
        if let Some(Err(error)) = link.as_deref().map(open_in_browser) {
            self.notify_important(format!("Could not open the browser. {error}"));
        }
    }

    pub(super) fn dismiss_ada(&mut self) {
        self.shell.ada.says = None;
        self.shell.ada.unwanted = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Simulation;

    const PAGE: &str = "https://ada.example.org/";

    fn lost(turn: u16) -> Fact {
        Fact {
            event: Event::CityLostInWar,
            who: Some("Carthage".into()),
            what: "Ostia".into(),
            turn,
        }
    }

    fn ada() -> Ada {
        Ada {
            page: page(PAGE),
            ..Ada::default()
        }
    }

    fn decoded(text: &str) -> Vec<u8> {
        let six = |c: u8| match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            _ => 63,
        };
        let bits: Vec<u8> = text
            .bytes()
            .flat_map(|c| (0..6).rev().map(move |i| six(c) >> i & 1))
            .collect();
        let (bytes, _) = bits.as_chunks::<8>();
        let byte = |b: &[u8; 8]| b.iter().fold(0, |n, bit| n << 1 | bit);
        bytes.iter().map(byte).collect()
    }

    #[test]
    fn the_link_says_what_happened() {
        let mut ada = ada();
        ada.hears(vec![lost(40)], 40);
        let link = ada.link("Rome", 41).unwrap();
        let context = link.strip_prefix(&format!("{PAGE}#game=")).unwrap();
        let mut told = vec![1, 0x01, 0x1B, 41, 0, 3];
        for name in ["Rome", "Carthage", "Ostia"] {
            told.push(name.len() as u8);
            told.extend(name.as_bytes());
        }
        told.extend([1, 0, 1, 2, 40, 0]);
        assert_eq!(decoded(context), told);
        ada.page = page("https://ada.example.org/#key=mine");
        let link = ada.link("Rome", 41).unwrap();
        assert!(link.starts_with("https://ada.example.org/#key=mine&game=AQEb"));
        // All three lengths of the last group.
        assert_eq!(
            [&b"a"[..], b"ab", b"abc"].map(base64url),
            ["YQ", "YWI", "YWJj"]
        );
    }

    #[test]
    fn only_an_https_address_is_a_page() {
        assert_eq!(page(&format!("  {PAGE}\n")).as_deref(), Some(PAGE));
        for no in [
            "",
            "http://ada.example.org/",
            "https://",
            "https://-o/",
            "https://ada.example.org/ --help",
            "https://ada.example.org/\"&calc",
            "file:///etc/passwd",
        ] {
            assert_eq!(page(no), None, "{no}");
        }
    }

    #[test]
    fn she_comes_seldom_and_not_at_all_once_she_is_closed() {
        let mut ada = ada();
        ada.hears(Vec::new(), 9);
        assert!(ada.says.is_none(), "nothing happened");
        ada.hears(vec![lost(10)], 10);
        assert!(ada.says.as_ref().unwrap().0.contains("Ostia"));
        ada.hears(Vec::new(), 11);
        assert!(ada.says.is_none(), "she stays for a turn");
        ada.hears(vec![lost(12)], 12);
        assert!(ada.says.is_none(), "too soon");
        assert_eq!(ada.facts.len(), 2, "she knows of it all the same");
        ada.hears(vec![lost(25)], 25);
        assert!(ada.says.is_some());
        (ada.says, ada.unwanted) = (None, true);
        ada.hears(vec![lost(90)], 90);
        assert!(ada.says.is_none());
    }

    #[test]
    fn without_a_page_she_does_not_exist() {
        let mut ada = Ada::of(&Player::last(Path::new("/nowhere")));
        ada.hears(vec![lost(10)], 10);
        assert!(ada.says.is_none() && ada.facts.is_empty());
        assert_eq!(ada.link("Rome", 10), None);
    }

    #[test]
    fn nobody_gets_the_ada_of_somebody_else() {
        let root = std::env::temp_dir().join(format!("civcraft-ada-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let of = |name: &str| {
            std::fs::write(root.join("players/last.txt"), name).unwrap();
            Ada::of(&Player::last(&root)).page
        };
        for name in ["Livia", "Marc"] {
            std::fs::create_dir_all(root.join("players").join(name)).unwrap();
        }
        let open = "https://ada.example.org/";
        let (hers, first) = (format!("{open}#key=livia"), format!("{open}#key=first"));
        std::fs::write(root.join("players/Livia").join(ADA_PATH), &hers).unwrap();
        std::fs::write(root.join(ADA_PATH), &first).unwrap();
        assert_eq!(of("Livia"), Some(hers.clone()));
        assert_eq!(of("Marc"), None, "a key is for one person");
        assert_eq!(of(""), Some(first));
        std::fs::write(root.join(ADA_PATH), open).unwrap();
        assert_eq!(of("Marc").as_deref(), Some(open));
        assert_eq!(of("Livia"), Some(hers));
    }

    #[test]
    fn a_link_stays_short_in_a_long_war() {
        let mut ada = ada();
        for turn in 0..99 {
            let mut fact = lost(turn);
            (fact.what, fact.who) = (format!("Ø{turn:0>99}"), Some(format!("ß{turn:0>99}")));
            ada.hears(vec![fact], turn.into());
        }
        assert_eq!(ada.facts.len(), FACTS);
        assert_eq!(ada.facts.back().unwrap().turn, 98);
        assert!(ada.link("Rome", 99).unwrap().len() < 1600);
    }

    #[test]
    fn a_city_that_is_gone_is_noticed_at_the_end_of_the_turn() {
        let mut game = Game::new(Simulation::new(crate::test_support::seeded_map()));
        game.shell.ada = ada();
        let city = CityState {
            name: "Veii".into(),
            disorder: false,
            wonder: None,
        };
        let before = BTreeMap::from([(CityId::new(77), city)]);
        game.tell_ada(&before, &before);
        assert!(game.shell.ada.says.is_none());
        game.tell_ada(&before, &BTreeMap::new());
        let (says, _) = game.shell.ada.says.as_ref().unwrap();
        assert_eq!(says, "Veii is gone. I'm sorry.");
        game.perform_action(UiAction::DismissAda);
        assert!(game.shell.ada.says.is_none() && game.shell.ada.unwanted);
    }
}
