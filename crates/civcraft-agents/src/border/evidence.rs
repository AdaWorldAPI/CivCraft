//! What a seat saw at its borders, as numbered versions, and the questions
//! those observations keep open.
//!
//! The writer ([`observe`]) publishes a version when something changed. A
//! [`Wake`] only names a version: the log is the authority. The reader
//! ([`Beliefs::wake`]) takes everything after the last version it consumed, so
//! a duplicate, late, reordered or lost wake changes nothing. If the log no
//! longer holds a version it needs, it reports the [`Gap`], calls every unit
//! it was following unseen, and starts again from what is in sight.
//!
//! Losing sight of a unit is [`Fact::OutOfSight`]. It never means that the
//! unit went home: only seeing it elsewhere ([`Fact::Away`]) does.

use crate::sonata::seam;
use civcraft_sim::agent_api::{CityId, DiplomaticNews, Pact, SeatView, UnitId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub type Tile = (i32, i32);

/// A foreign soldier this close to a city opens a question about it.
pub const REACH: i32 = 4;
/// The turns within which a sighting is asked to lead to war. The second
/// decides; the others are kept to measure how far ahead forecasts hold.
pub const LEADS: [u32; 3] = [2, 5, 20];
pub const TACTICAL: usize = 1;
/// The most deliberation steps each time questions are settled; what is left waits for the next.
pub const MAX_STEPS: u8 = 8;
const MAX_VERSIONS: usize = 16;
const MAX_FACTS: usize = 24;
const MAX_LOST: usize = 128;
const MAX_EPISODES: usize = 12;
const MAX_FORECASTS: usize = 64;

/// One thing the seat learned. All of it comes from its own view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fact {
    /// In sight near `city`: new, or moved since it was last seen.
    Seen {
        unit: UnitId,
        owner: u8,
        city: CityId,
        home: Tile,
        at: Tile,
        moves: u8,
    },
    /// No longer in sight. Where it is, is unknown.
    OutOfSight {
        unit: UnitId,
    },
    /// Its last known tile is in sight and it is not there. Still unknown.
    Vacant {
        unit: UnitId,
    },
    /// In sight, and no longer near any of our cities.
    Away {
        unit: UnitId,
    },
    WarOnUs {
        by: u8,
        forced: bool,
    },
    /// We declared, so the rival's own intent can no longer be observed.
    OurWar {
        on: u8,
    },
    CityLost {
        city: CityId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Published {
    pub version: u32,
    pub turn: u32,
    pub facts: Vec<Fact>,
}

/// A notice that `version` exists for `seat`. It carries no evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wake {
    pub seat: u8,
    pub version: u32,
}

/// Versions that were published but can no longer be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    pub from: u32,
    pub to: u32,
}

/// The newest published versions of one seat. A copied or loaded game copies
/// the log, so a branch never sees another branch's versions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Log {
    seat: u8,
    head: u32,
    kept: Vec<Published>,
}

impl Log {
    pub fn new(seat: u8) -> Self {
        Self {
            seat,
            ..Self::default()
        }
    }

    pub fn head(&self) -> u32 {
        self.head
    }

    /// Publishes the facts of one turn, or nothing when there are none. A
    /// crowded turn takes several versions, and the wake names the last.
    pub fn publish(&mut self, turn: u32, facts: Vec<Fact>) -> Option<Wake> {
        if facts.is_empty() {
            return None;
        }
        for part in facts.chunks(MAX_FACTS) {
            self.head += 1;
            self.kept.push(Published {
                version: self.head,
                turn,
                facts: part.to_vec(),
            });
        }
        self.trim(MAX_VERSIONS);
        Some(Wake {
            seat: self.seat,
            version: self.head,
        })
    }

    /// Keeps only the newest `count` versions.
    pub fn trim(&mut self, count: usize) {
        let extra = self.kept.len().saturating_sub(count);
        self.kept.drain(..extra);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sight {
    InSight,
    Unseen,
    Vacant,
    Away,
}

/// A foreign unit a question is about, as last seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub unit: UnitId,
    pub at: Tile,
    pub moves: u8,
    pub seen: u32,
    pub sight: Sight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Hostile,
    Quiet,
    /// It can no longer be judged.
    Censored,
}

/// "Will `rival` make war on us by `due`, now that its soldiers stand near
/// `city`?" However many windows ask it, one visit is one event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Episode {
    pub id: u32,
    pub rival: u8,
    pub city: CityId,
    pub home: Tile,
    pub opened: u32,
    pub version: u32,
    pub due: u32,
    pub units: Vec<Track>,
    /// Set once answered. The episode stays until its units are gone, so a
    /// parked army does not count as fresh evidence every few turns.
    pub outcome: Option<Outcome>,
    /// The defenders we promised the city, until `due` or a stand-down.
    pub guarded: bool,
    pub scout: Option<(UnitId, Tile)>,
    /// New evidence arrived since the last answer.
    pub ask: bool,
}

impl Episode {
    pub fn open(&self) -> bool {
        self.outcome.is_none()
    }

    /// The observation that lets the guard stand down before `due`.
    pub fn all_away(&self) -> bool {
        self.units.iter().all(|t| t.sight == Sight::Away)
    }

    pub fn unseen(&self) -> bool {
        self.units
            .iter()
            .any(|t| matches!(t.sight, Sight::Unseen | Sight::Vacant))
    }

    /// The soonest a unit could reach the city from where it was last seen.
    pub fn arrival(&self, view: &SeatView<'_>, now: u32) -> Option<u32> {
        self.units
            .iter()
            .filter(|t| t.sight != Sight::Away)
            .map(|t| {
                let steps = seam::distance(view, t.at, self.home).max(0) as u32;
                (t.seen + steps.div_ceil(u32::from(t.moves.max(1)))).max(now)
            })
            .min()
    }
}

/// What came of earlier visits by one rival, for each of [`LEADS`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub rival: u8,
    pub hostile: [u16; 3],
    pub quiet: [u16; 3],
    pub censored: u16,
}

impl Record {
    /// The chance that a visit leads to war within each lead, in hundredths.
    /// One war in four imagined earlier visits stands in for no history: a
    /// provisional estimate.
    pub fn chances(&self) -> [u8; 3] {
        let mut least = 0;
        std::array::from_fn(|i| {
            let (h, q) = (u32::from(self.hostile[i]), u32::from(self.quiet[i]));
            let chance = (100 * (h + 1) / (h + q + 4)) as u8;
            least = least.max(chance);
            least
        })
    }

    /// NARS frequency and confidence of "a visit leads to war" at `lead`.
    /// `None` without evidence, never a zero. Not a probability forecast:
    /// that is [`Self::chances`].
    pub fn truth(&self, lead: usize) -> Option<(f32, f32)> {
        let (h, q) = (f32::from(self.hostile[lead]), f32::from(self.quiet[lead]));
        let n = h + q;
        (n > 0.).then(|| (h / n, n / (n + 1.)))
    }
}

/// A probability written down before the outcome was known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forecast {
    pub episode: u32,
    pub rival: u8,
    pub issued: u32,
    pub version: u32,
    pub lead: u8,
    pub chance: u8,
}

impl Forecast {
    pub fn due(&self) -> u32 {
        self.issued + LEADS[usize::from(self.lead)]
    }
}

/// What one wake did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Consumed {
    pub versions: u32,
    pub gap: Option<Gap>,
    pub steps: u8,
    /// Work left over when [`MAX_STEPS`] ran out.
    pub unfinished: usize,
    pub resolved: Vec<(Forecast, Outcome)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Work {
    /// The record of a rival changed: its other open questions follow.
    Rival(u8),
    Episode(u32),
}

/// The reader's state: open questions, dated forecasts and what became of
/// earlier ones.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beliefs {
    seat: u8,
    consumed: u32,
    next: u32,
    pub episodes: Vec<Episode>,
    pub records: Vec<Record>,
    pub forecasts: Vec<Forecast>,
    frontier: BTreeSet<Work>,
}

impl Beliefs {
    pub fn new(seat: u8) -> Self {
        Self {
            seat,
            ..Self::default()
        }
    }

    pub fn consumed(&self) -> u32 {
        self.consumed
    }

    pub fn record(&self, rival: u8) -> Record {
        self.records
            .iter()
            .find(|r| r.rival == rival)
            .copied()
            .unwrap_or(Record {
                rival,
                ..Record::default()
            })
    }

    fn record_mut(&mut self, rival: u8) -> &mut Record {
        let at = match self.records.iter().position(|r| r.rival == rival) {
            Some(at) => at,
            None => {
                self.records.push(Record {
                    rival,
                    ..Record::default()
                });
                self.records.len() - 1
            }
        };
        &mut self.records[at]
    }

    /// Reads every version not consumed yet, then settles what is due by
    /// `now`. A wake for another seat is ignored.
    pub fn wake(&mut self, log: &Log, wake: Wake, now: u32) -> Consumed {
        let mut done = Consumed::default();
        if wake.seat != self.seat || log.seat != self.seat {
            return done;
        }
        if self.consumed < log.head {
            let oldest = log.kept.first().map_or(log.head + 1, |p| p.version);
            if oldest > self.consumed + 1 {
                done.gap = Some(Gap {
                    from: self.consumed + 1,
                    to: oldest - 1,
                });
                self.lose_sight(&mut done);
            }
            let from = self.consumed;
            for published in log.kept.iter().filter(|p| p.version > from) {
                // What fell due in between was settled before this version
                // was written, however late it is read.
                self.settle(published.turn.saturating_sub(1), &mut done);
                for fact in &published.facts {
                    self.take(fact, published, &mut done);
                }
                self.settle(published.turn, &mut done);
                done.versions += 1;
            }
            self.consumed = log.head;
        }
        self.settle(now, &mut done);
        done
    }

    /// What became of the units we followed is unknown, and so is whether the
    /// forecasts came true in the meantime. Promises to the cities stand.
    fn lose_sight(&mut self, done: &mut Consumed) {
        for f in std::mem::take(&mut self.forecasts) {
            self.record_mut(f.rival).censored += 1;
            done.resolved.push((f, Outcome::Censored));
        }
        for e in &mut self.episodes {
            for t in &mut e.units {
                if t.sight == Sight::InSight {
                    t.sight = Sight::Unseen;
                }
            }
            self.frontier.insert(Work::Episode(e.id));
        }
    }

    fn take(&mut self, fact: &Fact, published: &Published, done: &mut Consumed) {
        let turn = published.turn;
        match *fact {
            Fact::Seen {
                unit,
                owner,
                city,
                home,
                at,
                moves,
            } => {
                let track = Track {
                    unit,
                    at,
                    moves,
                    seen: turn,
                    sight: Sight::InSight,
                };
                let known = self
                    .episodes
                    .iter_mut()
                    .find(|e| e.rival == owner && e.city == city);
                let id = if let Some(e) = known {
                    match e.units.iter_mut().find(|t| t.unit == unit) {
                        Some(old) => *old = track,
                        None => e.units.push(track),
                    }
                    e.id
                } else if self.episodes.len() < MAX_EPISODES {
                    self.next += 1;
                    self.episodes.push(Episode {
                        id: self.next,
                        rival: owner,
                        city,
                        home,
                        opened: turn,
                        version: published.version,
                        due: turn + LEADS[TACTICAL],
                        units: vec![track],
                        outcome: None,
                        guarded: false,
                        scout: None,
                        ask: true,
                    });
                    self.forecast(self.next, owner, turn, published.version);
                    self.next
                } else {
                    return;
                };
                self.frontier.insert(Work::Episode(id));
            }
            Fact::OutOfSight { unit } => self.mark(unit, Sight::Unseen),
            Fact::Vacant { unit } => self.mark(unit, Sight::Vacant),
            Fact::Away { unit } => self.mark(unit, Sight::Away),
            Fact::WarOnUs { by, forced } => {
                let outcome = if forced {
                    Outcome::Censored
                } else {
                    Outcome::Hostile
                };
                self.close(turn, done, |f| (f.rival == by).then_some(outcome));
            }
            Fact::OurWar { on } => {
                self.close(turn, done, |f| (f.rival == on).then_some(Outcome::Censored));
            }
            Fact::CityLost { city } => {
                let gone: Vec<u32> = self
                    .episodes
                    .iter()
                    .filter(|e| e.city == city)
                    .map(|e| e.id)
                    .collect();
                self.close(turn, done, |f| {
                    gone.contains(&f.episode).then_some(Outcome::Censored)
                });
                self.episodes.retain(|e| e.city != city);
            }
        }
    }

    fn forecast(&mut self, episode: u32, rival: u8, issued: u32, version: u32) {
        let chances = self.record(rival).chances();
        for (lead, chance) in chances.into_iter().enumerate() {
            if self.forecasts.len() < MAX_FORECASTS {
                self.forecasts.push(Forecast {
                    episode,
                    rival,
                    issued,
                    version,
                    lead: lead as u8,
                    chance,
                });
            }
        }
    }

    fn mark(&mut self, unit: UnitId, sight: Sight) {
        for e in &mut self.episodes {
            for t in e.units.iter_mut().filter(|t| t.unit == unit) {
                t.sight = sight;
                self.frontier.insert(Work::Episode(e.id));
            }
        }
    }

    /// Judges the forecasts `judge` has an outcome for. A war after a
    /// forecast's due turn does not make that forecast come true.
    fn close(
        &mut self,
        turn: u32,
        done: &mut Consumed,
        judge: impl Fn(&Forecast) -> Option<Outcome>,
    ) {
        for f in std::mem::take(&mut self.forecasts) {
            let Some(mut outcome) = judge(&f) else {
                self.forecasts.push(f);
                continue;
            };
            if outcome != Outcome::Quiet && turn > f.due() {
                outcome = Outcome::Quiet;
            }
            let lead = usize::from(f.lead);
            let record = self.record_mut(f.rival);
            match outcome {
                Outcome::Hostile => record.hostile[lead] += 1,
                Outcome::Quiet => record.quiet[lead] += 1,
                Outcome::Censored => record.censored += 1,
            }
            if lead == TACTICAL
                && let Some(e) = self.episodes.iter_mut().find(|e| e.id == f.episode)
            {
                e.outcome = Some(outcome);
                self.frontier.insert(Work::Episode(e.id));
                self.frontier.insert(Work::Rival(f.rival));
            }
            done.resolved.push((f, outcome));
        }
    }

    /// Works through what changed, one step at a time, until nothing is left.
    /// Quiet questions cost nothing.
    fn settle(&mut self, now: u32, done: &mut Consumed) {
        self.close(now, done, |f| (now > f.due()).then_some(Outcome::Quiet));
        // A question whose forecast was censored still ends on its due turn.
        for e in self.episodes.iter_mut().filter(|e| e.open() && now > e.due) {
            e.outcome = Some(Outcome::Censored);
            self.frontier.insert(Work::Episode(e.id));
        }
        let mut steps = 0;
        while !self.frontier.is_empty() && steps < MAX_STEPS {
            steps += 1;
            for work in std::mem::take(&mut self.frontier) {
                match work {
                    Work::Rival(rival) => {
                        let related = self
                            .episodes
                            .iter()
                            .filter(|e| e.rival == rival && e.open());
                        self.frontier.extend(related.map(|e| Work::Episode(e.id)));
                    }
                    Work::Episode(id) => {
                        if let Some(e) = self.episodes.iter_mut().find(|e| e.id == id) {
                            e.ask = e.open();
                            if !e.open() || e.all_away() {
                                e.guarded = false;
                                e.scout = None;
                            }
                        }
                    }
                }
            }
        }
        done.steps = done.steps.saturating_add(steps);
        done.unfinished = self.frontier.len();
        // An answered visit is over once none of its units is in sight.
        self.episodes
            .retain(|e| e.open() || e.units.iter().any(|t| t.sight == Sight::InSight));
    }
}

/// What the writer last published, so that it says only what changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watch {
    in_sight: Vec<(UnitId, Tile)>,
    lost: Vec<(UnitId, Tile)>,
    cities: Vec<CityId>,
    wars: Vec<u8>,
}

impl Watch {
    /// Forget what was said, so that everything in sight is said again.
    pub fn restart(&mut self) {
        self.in_sight.clear();
        self.lost.clear();
    }

    pub fn observe(&mut self, view: &SeatView<'_>) -> Vec<Fact> {
        let mut facts = Vec::new();
        let seat = view.seat();
        let small = |owner: usize| u8::try_from(owner).unwrap_or(u8::MAX);
        let relations = view.relations();
        let mut wars: Vec<u8> = Vec::new();
        for r in relations.iter().filter(|r| r.pact == Pact::War) {
            let by = small(r.rival);
            wars.push(by);
            if !self.wars.contains(&by) {
                let told = view.diplomatic_news().iter().find_map(|news| match news {
                    DiplomaticNews::WarDeclared { by, on, forced }
                        if *by == r.rival && *on == seat =>
                    {
                        Some(*forced)
                    }
                    _ => None,
                });
                facts.push(match told {
                    Some(forced) => Fact::WarOnUs { by, forced },
                    None => Fact::OurWar { on: by },
                });
            }
        }
        self.wars = wars;

        let cities = view.cities();
        for gone in &self.cities {
            if !cities.iter().any(|c| c.id == *gone) {
                facts.push(Fact::CityLost { city: *gone });
            }
        }
        self.cities = cities.iter().map(|c| c.id).collect();

        let seen = view.seen_units();
        let mut now = Vec::new();
        for u in &seen {
            let at_peace = relations
                .iter()
                .any(|r| r.rival == u.owner && r.pact == Pact::Peace && r.master != Some(seat));
            let stats = u.kind.stats();
            if !at_peace || !u.kind.is_military() || u.kind.is_naval() || stats.attack <= 0 {
                continue;
            }
            let at = (u.x, u.y);
            let near = cities
                .iter()
                .map(|c| (seam::distance(view, at, (c.x, c.y)), c))
                .filter(|(d, _)| *d <= REACH)
                .min_by_key(|(d, c)| (*d, c.id));
            let Some((_, city)) = near else {
                continue;
            };
            now.push((u.id, at));
            if !self.in_sight.contains(&(u.id, at)) {
                facts.push(Fact::Seen {
                    unit: u.id,
                    owner: small(u.owner),
                    city: city.id,
                    home: (city.x, city.y),
                    at,
                    moves: stats.moves.clamp(1, 255) as u8,
                });
            }
        }
        let current = |id: &UnitId| now.iter().any(|(n, _)| n == id);
        let left: Vec<_> = self
            .in_sight
            .iter()
            .filter(|(id, _)| !current(id))
            .copied()
            .collect();
        self.lost.retain(|(id, _)| !current(id));
        for (unit, at) in left {
            if !seen.iter().any(|u| u.id == unit) {
                facts.push(Fact::OutOfSight { unit });
            }
            self.lost.push((unit, at));
        }
        self.lost.retain(|&(unit, at)| {
            if seen.iter().any(|u| u.id == unit) {
                facts.push(Fact::Away { unit });
                return false;
            }
            if view.tile(at.0, at.1).is_some_and(|t| t.visible) {
                facts.push(Fact::Vacant { unit });
                return false;
            }
            true
        });
        // Forget the oldest of too many. They stay unseen for the reader.
        let extra = self.lost.len().saturating_sub(MAX_LOST);
        self.lost.drain(..extra);
        self.in_sight = now;
        facts
    }
}

#[cfg(test)]
mod tests;
