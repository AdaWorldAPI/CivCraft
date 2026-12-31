//! The conversations themselves. They live here, typed, and not in graph-flow's `Context`,
//! which would keep them as JSON: there is only the number of one.

use commentary::{Moment, Voice};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

/// The most words of the player that are kept from one answer.
pub const HEARD: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    Voice,
    Player,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub who: Who,
    pub text: String,
    /// Why this is not the voice's own answer.
    pub plain_because: Option<String>,
}

/// What a voice may speak of, as `commentary` wants it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    kind: u8,
    facts: Vec<String>,
    names: Vec<String>,
    plain: String,
}

const KINDS: [commentary::Kind; 4] = [
    commentary::Kind::TurningPoint,
    commentary::Kind::MissedChance,
    commentary::Kind::WellPlayed,
    commentary::Kind::Setback,
];

impl Topic {
    #[must_use]
    pub fn new(moment: &Moment) -> Self {
        let kind = KINDS.iter().position(|k| *k == moment.kind);
        Self {
            kind: kind.expect("a kind this crate knows") as u8,
            facts: moment.facts.clone(),
            names: moment.names.clone(),
            plain: moment.plain.clone(),
        }
    }

    #[must_use]
    pub fn moment(&self) -> Moment {
        Moment {
            kind: KINDS[usize::from(self.kind) % KINDS.len()],
            facts: self.facts.clone(),
            names: self.names.clone(),
            certified: None,
            plain: self.plain.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talk {
    pub topic: Topic,
    /// Goes up when the finding behind the topic is replaced.
    pub version: u32,
    pub coach: bool,
    /// Every name in this game, so that a wrong one is noticed.
    pub world: Vec<String>,
    pub lines: Vec<Line>,
}

impl Talk {
    #[must_use]
    pub fn voice(&self) -> Voice {
        if self.coach {
            Voice::Coach
        } else {
            Voice::Companion
        }
    }

    pub fn is_name(&self, word: &str) -> bool {
        self.world.iter().any(|name| name == word)
    }

    /// How often the player has answered.
    #[must_use]
    pub fn answers(&self) -> usize {
        self.lines.iter().filter(|l| l.who == Who::Player).count()
    }

    /// The player's turn is over and the voice's has come.
    #[must_use]
    pub fn owes_a_reply(&self) -> bool {
        self.lines.last().is_none_or(|l| l.who == Who::Player)
    }
}

/// Which finding of which conversation a session is about. This number is all that graph-flow
/// holds: the conversation in the upper half, the version of its topic in the lower.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointer {
    pub talk: u32,
    pub version: u32,
}

impl From<Pointer> for u64 {
    fn from(p: Pointer) -> Self {
        Self::from(p.talk) << 32 | Self::from(p.version)
    }
}

impl From<u64> for Pointer {
    fn from(n: u64) -> Self {
        Self {
            talk: (n >> 32) as u32,
            version: n as u32,
        }
    }
}

#[derive(Default)]
pub struct Talks(Mutex<BTreeMap<u32, Talk>>);

impl Talks {
    /// Starts a conversation about a moment.
    pub fn open(&self, moment: &Moment, voice: Voice, world: &[String]) -> Pointer {
        let mut all = self.0.lock().expect("no panic while held");
        let talk = all.keys().next_back().map_or(1, |last| last + 1);
        let words = world.iter().chain(&moment.names);
        let mut world: Vec<String> = words
            .flat_map(|name| name.split_whitespace())
            .map(str::to_owned)
            .collect();
        world.sort();
        world.dedup();
        all.insert(
            talk,
            Talk {
                topic: Topic::new(moment),
                version: 1,
                coach: voice == Voice::Coach,
                world,
                lines: Vec::new(),
            },
        );
        Pointer { talk, version: 1 }
    }

    /// Another finding takes the place of the old one. Sessions about the old one stop.
    pub fn replace(&self, talk: u32, moment: &Moment) -> Option<Pointer> {
        let mut all = self.0.lock().expect("no panic while held");
        let found = all.get_mut(&talk)?;
        found.topic = Topic::new(moment);
        found.version += 1;
        let version = found.version;
        Some(Pointer { talk, version })
    }

    /// The conversation, if its topic is still the one the pointer was made for.
    #[must_use]
    pub fn get(&self, at: Pointer) -> Option<Talk> {
        let all = self.0.lock().expect("no panic while held");
        all.get(&at.talk)
            .filter(|t| t.version == at.version)
            .cloned()
    }

    /// Adds a line; false when the topic is gone or it is not that side's turn.
    pub fn say(&self, at: Pointer, line: Line) -> bool {
        let mut all = self.0.lock().expect("no panic while held");
        let talk = all.get_mut(&at.talk).filter(|t| t.version == at.version);
        let Some(talk) = talk.filter(|t| t.owes_a_reply() == (line.who == Who::Voice)) else {
            return false;
        };
        talk.lines.push(line);
        true
    }

    /// The player's answer. It is text to reply to and nothing else: no fact, no order.
    pub fn answer(&self, at: Pointer, text: &str) -> bool {
        let words: Vec<_> = text.split_whitespace().take(HEARD).collect();
        let text = words.join(" ").replace(['«', '»'], "\"");
        !text.is_empty()
            && self.say(
                at,
                Line {
                    who: Who::Player,
                    text,
                    plain_because: None,
                },
            )
    }

    /// # Errors
    /// When the file cannot be written.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let all = self.0.lock().expect("no panic while held");
        let bytes = bincode::serialize(&*all).expect("plain data");
        std::fs::write(path, bytes)
    }

    /// # Errors
    /// When the file is missing or is not one of ours.
    pub fn load(path: &Path) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let all = bincode::deserialize(&bytes).map_err(std::io::Error::other)?;
        Ok(Self(Mutex::new(all)))
    }
}
