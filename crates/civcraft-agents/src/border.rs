//! One strategic choice for a neighbour's soldiers near one of our cities at
//! peace: leave it to the Director, look, or guard. Any [`Strategist`] makes
//! it from the same facts with the same options, and Sonata carries it out,
//! so two of them differ in deliberation alone. See `docs/BORDER_CHOICE.md`.
//!
//! Each turn: publish what the seat sees ([`evidence`]), wake the reader,
//! ask the strategist about each question that new evidence reached, check
//! the answer against the version and turn it was made for, then let Sonata
//! play under the resulting [`Orders`]. Prompts between turns are answered
//! under the same orders.

mod effect;
pub mod evidence;
mod horizon;
mod imagine;
mod recorded;
mod weigh;

pub use crate::sonata::Orders;
pub use effect::Effect;
pub use evidence::{LEADS, TACTICAL};
pub use horizon::{GUARD_AT, Horizon};
pub use imagine::Imagined;
pub use recorded::{Recorded, prompt_text};
pub use weigh::Weigh;

use crate::sonata::{Sonata, seam};
use bincode::Options;
use civcraft_sim::agent_api::{
    AgentMemory, Attitude, CityId, Command, MAX_MEMORY_BYTES, Prompt, SeatAgent, SeatTurn,
    SeatView, UnitId,
};
use evidence::{Beliefs, Consumed, Episode, Log, Outcome, Record, Sight, Tile, Track, Wake, Watch};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stance {
    /// The Director's own rule. A guard promised earlier stays.
    Follow,
    /// Send a spare soldier to look where the units were last seen.
    Scout,
    /// One more defender for the city until the question is answered.
    Guard,
}

impl Stance {
    pub fn name(self) -> &'static str {
        match self {
            Self::Follow => "follow",
            Self::Scout => "scout",
            Self::Guard => "guard",
        }
    }
}

/// Everything a strategist may use. It is all known to the seat now.
#[derive(Clone, Debug)]
pub struct Question {
    pub episode: u32,
    pub version: u32,
    pub turn: u32,
    pub rival: usize,
    pub city: CityId,
    pub opened: u32,
    pub due: u32,
    pub units: Vec<Track>,
    pub record: Record,
    /// The chance of war within each of [`LEADS`], in hundredths.
    pub chances: [u8; 3],
    /// How the rival's leader feels about us, as its advisor says.
    pub attitude: Option<Attitude>,
    pub defenders: usize,
    pub guarded: bool,
    /// The last turn on which a spare soldier can still arrive first.
    pub last_safe: Option<u32>,
    pub options: Vec<Stance>,
    /// What an attack now would do, under each option, if the units in sight
    /// attacked at once. A comparison of plans, not evidence of intent.
    pub imagined: Option<Imagined>,
    /// How much a guard would change, with its uncertainty. `None` is unknown.
    pub effect: Option<Effect>,
}

impl Question {
    /// Every unit was seen again, away from our cities.
    pub fn all_away(&self) -> bool {
        self.units.iter().all(|t| t.sight == Sight::Away)
    }

    pub fn unseen(&self) -> usize {
        let lost = |t: &&Track| matches!(t.sight, Sight::Unseen | Sight::Vacant);
        self.units.iter().filter(lost).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Choose(Stance),
    /// No answer yet. The Director's rule stands, and the question is kept
    /// for a later turn unless the evidence moves on first.
    Later,
    /// The strategist is not available. The Director's rule stands, and the
    /// choice is not the strategist's own.
    Unavailable,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub reply: Reply,
    /// One word for reports.
    pub reason: &'static str,
    /// Reasoning steps that ran, for reports; empty when there are none.
    pub steps: String,
}

impl Answer {
    pub fn new(reply: Reply, reason: &'static str) -> Self {
        Self {
            reply,
            reason,
            steps: String::new(),
        }
    }
}

/// Makes the choice. It keeps no state, as a [`SeatAgent`] keeps none.
pub trait Strategist: Sync {
    fn decide(&self, question: &Question) -> Answer;

    /// Whether to spend imagined turns on [`Question::imagined`].
    fn imagines(&self) -> bool {
        false
    }

    /// Whether to work out [`Question::effect`].
    fn weighs(&self) -> bool {
        false
    }

    /// The forecast written down when `units` soldiers come near: the chance
    /// of war within each of [`LEADS`], in hundredths.
    fn chances(&self, record: &Record, _units: usize) -> [u8; 3] {
        record.chances()
    }

    /// A city of ours that gets one more defender whatever the answers are.
    /// Experiments use it to give an order that the player did not.
    fn guards(&self, _view: &SeatView<'_>) -> Option<CityId> {
        None
    }
}

/// Always leaves the choice to the Director: the whole path with no effect.
pub struct PassThrough;

impl Strategist for PassThrough {
    fn decide(&self, _: &Question) -> Answer {
        Answer::new(Reply::Choose(Stance::Follow), "passthrough")
    }
}

/// A choice and what it was made from. It acts at most once, and only on the
/// turn and version it was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    pub episode: u32,
    pub version: u32,
    pub turn: u32,
    pub stance: Stance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Newer evidence was consumed after it was made.
    Outdated,
    /// It was made for another turn.
    Late,
    /// The question is answered, or gone.
    Closed,
    NotAnOption,
}

impl Proposal {
    pub fn admit(
        &self,
        beliefs: &Beliefs,
        turn: u32,
        options: &[Stance],
    ) -> Result<Stance, Refusal> {
        let open = beliefs
            .episodes
            .iter()
            .any(|e| e.id == self.episode && e.open());
        if self.version != beliefs.consumed() {
            Err(Refusal::Outdated)
        } else if self.turn != turn {
            Err(Refusal::Late)
        } else if !open {
            Err(Refusal::Closed)
        } else if !options.contains(&self.stance) {
            Err(Refusal::NotAnOption)
        } else {
            Ok(self.stance)
        }
    }
}

/// What this layer saves in front of Sonata's own notes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Notes {
    log: Log,
    watch: Watch,
    beliefs: Beliefs,
    orders: Orders,
    /// Questions whose answer is still outstanding: episode and version.
    pending: Vec<(u32, u32)>,
}

const MAGIC: [u8; 4] = *b"BRD1";

fn codec() -> impl Options {
    bincode::DefaultOptions::new().with_fixint_encoding()
}

impl Notes {
    fn new(seat: usize) -> Self {
        let seat = u8::try_from(seat).unwrap_or(u8::MAX);
        Self {
            log: Log::new(seat),
            beliefs: Beliefs::new(seat),
            ..Self::default()
        }
    }

    /// Splits the slot into our notes and Sonata's. Notes that cannot be read
    /// start afresh; Sonata's part is then the whole slot, which Sonata
    /// checks for itself.
    fn split(bytes: &[u8], seat: usize) -> (Self, AgentMemory) {
        let read = || {
            let rest = bytes.strip_prefix(&MAGIC)?;
            let (len, rest) = rest.split_first_chunk::<4>()?;
            let (ours, sonata) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
            Some((codec().deserialize(ours).ok()?, sonata.to_vec()))
        };
        read().unwrap_or_else(|| (Self::new(seat), bytes.to_vec()))
    }

    /// Sonata's notes come first: if both do not fit, ours lose their old
    /// versions, then everything.
    fn join(mut self, sonata: &[u8]) -> AgentMemory {
        let wrap = |notes: &Self| {
            let ours = codec().serialize(notes).expect("plain data");
            [
                &MAGIC,
                &(ours.len() as u32).to_le_bytes()[..],
                &ours,
                sonata,
            ]
            .concat()
        };
        let whole = wrap(&self);
        if whole.len() <= MAX_MEMORY_BYTES {
            return whole;
        }
        self.log.trim(1);
        let trimmed = wrap(&self);
        if trimmed.len() <= MAX_MEMORY_BYTES {
            trimmed
        } else {
            sonata.to_vec()
        }
    }
}

const SONATA: Sonata<true> = Sonata::<true>;

/// The Director's player with the border choice made by `S`.
pub struct Directed<S>(pub S);

impl<S: Strategist> SeatAgent for Directed<S> {
    fn configure_profile(
        &self,
        memory: &mut AgentMemory,
        source: Option<&str>,
    ) -> Result<Option<serde_json::Value>, String> {
        if memory.is_empty() {
            return SONATA.configure_profile(memory, source);
        }
        let (notes, mut sonata) = Notes::split(memory, 0);
        let report = SONATA.configure_profile(&mut sonata, source)?;
        *memory = if memory.starts_with(&MAGIC) {
            notes.join(&sonata)
        } else {
            sonata
        };
        Ok(report)
    }

    fn take_turn(&self, turn: &mut SeatTurn<'_>) {
        let seat = turn.view().seat();
        let (mut notes, sonata) = Notes::split(turn.memory(), seat);
        self.learn(turn, &mut notes);
        self.deliberate(turn, &mut notes, &sonata);
        notes.orders = orders(turn, &mut notes.beliefs);
        if let Some(city) = self.0.guards(&turn.view()) {
            let cities = turn.view().cities();
            let place = cities.iter().find(|c| c.id == city).map(|c| (c.x, c.y));
            notes.orders.guard = place.or(notes.orders.guard);
        }
        *turn.memory() = sonata;
        SONATA.play(turn, notes.orders);
        let sonata = std::mem::take(turn.memory());
        *turn.memory() = notes.join(&sonata);
    }

    fn answer(&self, view: &SeatView<'_>, memory: &mut AgentMemory, prompt: &Prompt) -> Command {
        let (notes, mut sonata) = Notes::split(memory, view.seat());
        let command = SONATA.respond(view, &mut sonata, prompt, notes.orders);
        *memory = notes.join(&sonata);
        command
    }
}

fn guarded(beliefs: &Beliefs) -> Vec<u32> {
    beliefs
        .episodes
        .iter()
        .filter(|e| e.guarded)
        .map(|e| e.id)
        .collect()
}

fn report_wake(
    turn: &mut SeatTurn<'_>,
    notes: &Notes,
    done: &Consumed,
    kept: usize,
    guards: &[u32],
) {
    if done.versions > 0 || done.unfinished > 0 {
        let gap = done
            .gap
            .map_or("-".into(), |g| format!("{}..{}", g.from, g.to));
        turn.trace(
            "border_wake",
            &format!(
                "version={} steps={} gap={gap}",
                notes.beliefs.consumed(),
                done.steps
            ),
        );
    }
    for (f, outcome) in &done.resolved {
        let word = match outcome {
            Outcome::Hostile => "hostile",
            Outcome::Quiet => "quiet",
            Outcome::Censored => "censored",
        };
        let lead = LEADS[usize::from(f.lead)];
        turn.trace(
            "border_resolved",
            &format!(
                "episode={} rival={} lead={lead} issued={} due={} chance={} outcome={word}",
                f.episode,
                f.rival,
                f.issued,
                f.due(),
                f.chance
            ),
        );
    }
    for f in notes.beliefs.forecasts.iter().skip(kept) {
        turn.trace(
            "border_forecast",
            &format!(
                "episode={} rival={} lead={} issued={} due={} version={} chance={}",
                f.episode,
                f.rival,
                LEADS[usize::from(f.lead)],
                f.issued,
                f.due(),
                f.version,
                f.chance
            ),
        );
    }
    let still = guarded(&notes.beliefs);
    for id in guards.iter().filter(|id| !still.contains(id)) {
        let away = notes
            .beliefs
            .episodes
            .iter()
            .any(|e| e.id == *id && e.open());
        let reason = if away { "seen_elsewhere" } else { "answered" };
        turn.trace("border_release", &format!("episode={id} reason={reason}"));
    }
}

impl<S: Strategist> Directed<S> {
    /// Publishes what is new and has the reader consume it.
    fn learn(&self, turn: &mut SeatTurn<'_>, notes: &mut Notes) {
        if self.read(turn, notes) {
            notes.watch.restart();
            self.read(turn, notes);
        }
    }

    /// One round of it; true when the reader found a gap.
    fn read(&self, turn: &mut SeatTurn<'_>, notes: &mut Notes) -> bool {
        let now = turn.view().turn();
        let facts = notes.watch.observe(&turn.view());
        let forecasts = notes.beliefs.forecasts.len();
        let guards: Vec<u32> = guarded(&notes.beliefs);
        let wake = notes.log.publish(now, facts).unwrap_or(Wake {
            seat: turn.view().seat() as u8,
            version: notes.log.head(),
        });
        let done = notes.beliefs.wake(&notes.log, wake, now);
        let kept = forecasts.saturating_sub(done.resolved.len());
        for at in kept..notes.beliefs.forecasts.len() {
            let f = notes.beliefs.forecasts[at];
            let opened = notes.beliefs.episodes.iter().find(|e| e.id == f.episode);
            if let Some(e) = opened {
                let chances = self
                    .0
                    .chances(&notes.beliefs.record(f.rival), e.units.len());
                notes.beliefs.forecasts[at].chance = chances[usize::from(f.lead)];
            }
        }
        report_wake(turn, notes, &done, kept, &guards);
        done.gap.is_some()
    }

    /// Asks about every question new evidence reached, and about those still
    /// waiting for an answer to the same evidence.
    fn deliberate(&self, turn: &mut SeatTurn<'_>, notes: &mut Notes, sonata: &[u8]) {
        let now = turn.view().turn();
        let consumed = notes.beliefs.consumed();
        notes.pending.retain(|&(_, version)| version == consumed);
        let asked: Vec<u32> = notes
            .beliefs
            .episodes
            .iter()
            .filter(|e| e.open() && (e.ask || notes.pending.iter().any(|p| p.0 == e.id)))
            .map(|e| e.id)
            .collect();
        for id in asked {
            let Some(place) = notes.beliefs.episodes.iter().position(|e| e.id == id) else {
                continue;
            };
            let episode = notes.beliefs.episodes[place].clone();
            let (question, scout) = self.question(turn, &notes.beliefs, &episode, sonata);
            report_question(turn, &question);
            let answer = self.0.decide(&question);
            notes.pending.retain(|p| p.0 != id);
            let (word, chosen) = match answer.reply {
                Reply::Choose(stance) => (stance.name(), Some(stance)),
                Reply::Later => {
                    notes.pending.push((id, consumed));
                    ("later", None)
                }
                Reply::Unavailable => ("fallback", None),
            };
            let steps = if answer.steps.is_empty() {
                "-"
            } else {
                &answer.steps
            };
            turn.trace(
                "border_answer",
                &format!(
                    "episode={id} stance={word} by={consumed} reason={} recipes={steps}",
                    answer.reason
                ),
            );
            notes.beliefs.episodes[place].ask = false;
            let Some(stance) = chosen else {
                continue;
            };
            let proposal = Proposal {
                episode: id,
                version: question.version,
                turn: question.turn,
                stance,
            };
            match proposal.admit(&notes.beliefs, now, &question.options) {
                Ok(Stance::Guard) => notes.beliefs.episodes[place].guarded = true,
                Ok(Stance::Scout) => notes.beliefs.episodes[place].scout = scout,
                Ok(Stance::Follow) => {}
                Err(why) => turn.trace("border_refused", &format!("episode={id} why={why:?}")),
            }
        }
    }

    fn question(
        &self,
        turn: &SeatTurn<'_>,
        beliefs: &Beliefs,
        e: &Episode,
        sonata: &[u8],
    ) -> (Question, Option<(UnitId, Tile)>) {
        let view = turn.view();
        let now = view.turn();
        let mut spare = seam::spare(&view, sonata);
        spare.sort_by_key(|&(id, _, at)| (seam::distance(&view, at, e.home), id));
        let nearest = spare.iter().find(|(.., at)| *at != e.home);
        let last_safe = nearest.and_then(|&(id, ..)| {
            let march = view.travel_turns(id, e.home.0, e.home.1)?.max(0) as u32;
            e.arrival(&view, now)?.checked_sub(march)
        });
        let scout = scout(&view, e, &spare);
        let mut options = vec![Stance::Follow, Stance::Guard];
        if scout.is_some() {
            options.push(Stance::Scout);
        }
        let imagined = (self.0.imagines() && e.units.iter().any(|t| t.sight == Sight::InSight))
            .then(|| imagine::attack_now(&view, e, nearest.map(|n| n.0)))
            .flatten();
        let effect = self
            .0
            .weighs()
            .then(|| effect::of_a_guard(&view, sonata, e, nearest.map(|n| n.0)))
            .flatten();
        let record = beliefs.record(e.rival);
        let defenders = view
            .units()
            .iter()
            .filter(|u| (u.x, u.y) == e.home && u.kind.is_military() && u.kind.stats().defense > 0)
            .count();
        let question = Question {
            episode: e.id,
            version: beliefs.consumed(),
            turn: now,
            rival: usize::from(e.rival),
            city: e.city,
            opened: e.opened,
            due: e.due,
            units: e.units.clone(),
            record,
            chances: self.0.chances(&record, e.units.len()),
            attitude: attitude(&view, e.rival),
            defenders,
            guarded: e.guarded,
            last_safe,
            options,
            imagined,
            effect,
        };
        (question, scout)
    }
}

fn attitude(view: &SeatView<'_>, rival: u8) -> Option<Attitude> {
    let relations = view.relations();
    let known = relations.iter().find(|r| r.rival == usize::from(rival))?;
    Some(known.attitude)
}

/// A spare soldier who can stand beside the last known place of a unit we
/// lost sight of, within two turns. The scout already sent keeps the job.
fn scout(
    view: &SeatView<'_>,
    e: &Episode,
    spare: &[(UnitId, civcraft_sim::agent_api::UnitKind, Tile)],
) -> Option<(UnitId, Tile)> {
    let lost = |t: &&Track| matches!(t.sight, Sight::Unseen | Sight::Vacant);
    let target = e.units.iter().find(lost)?.at;
    let sent = |id: UnitId| e.scout.is_some_and(|(old, _)| old == id);
    let mut near: Vec<_> = spare
        .iter()
        .map(|&(id, _, at)| (!sent(id), seam::distance(view, at, target), id, at))
        .collect();
    near.sort_unstable();
    near.into_iter().take(3).find_map(|(_, _, id, at)| {
        let tile = seam::lookout(view, target, at)?;
        view.travel_turns(id, tile.0, tile.1)
            .filter(|&turns| turns <= 2)
            .map(|_| (id, tile))
    })
}

fn report_question(turn: &mut SeatTurn<'_>, q: &Question) {
    let count = |sight| q.units.iter().filter(|t| t.sight == sight).count();
    let options: Vec<_> = q.options.iter().map(|s| s.name()).collect();
    let word = |held: bool| if held { "held" } else { "lost" };
    let imagined = q.imagined.map_or("-".into(), |i| {
        format!(
            "follow:{},guard:{}",
            word(i.follow_holds),
            word(i.guard_holds)
        )
    });
    let detail = format!(
        "episode={} rival={} city={} opened={} due={} version={} now={} insight={} unseen={} away={} p2={} p5={} p20={} safe={} options={} imagined={imagined} attitude={}",
        q.episode,
        q.rival,
        q.city.get(),
        q.opened,
        q.due,
        q.version,
        q.turn,
        count(Sight::InSight),
        q.unseen(),
        count(Sight::Away),
        q.chances[0],
        q.chances[1],
        q.chances[2],
        q.last_safe.map_or("-".into(), |t| t.to_string()),
        options.join(","),
        q.attitude
            .map_or("-".into(), |a| format!("{a:?}").to_lowercase()),
    );
    turn.trace("border_question", &detail);
    if let Some(e) = q.effect {
        turn.trace(
            "border_effect",
            &format!(
                "episode={} follow={:.3} guard={:.3} low={:.3} high={:.3} worth={:.0} spare={}",
                q.episode, e.follow, e.guard, e.low, e.high, e.worth, e.spare
            ),
        );
    }
    if let Some(i) = q.imagined {
        turn.trace(
            "border_imagined",
            &format!("turns={} games={}", i.turns, i.games),
        );
    }
}

/// Turns the promises into orders, and moves the scout. Several guarded
/// cities share one order: the soonest due comes first.
fn orders(turn: &mut SeatTurn<'_>, beliefs: &mut Beliefs) -> Orders {
    let guard = beliefs
        .episodes
        .iter()
        .filter(|e| e.guarded)
        .min_by_key(|e| (e.due, e.id))
        .map(|e| e.home);
    let mut lent = None;
    for e in &mut beliefs.episodes {
        let Some((unit, to)) = e.scout else {
            continue;
        };
        let soldier = turn.view().units().into_iter().find(|u| u.id == unit);
        // Once it stood on the lookout for a turn it goes back to Sonata.
        let arrived = soldier.as_ref().is_some_and(|u| (u.x, u.y) == to);
        let going = !arrived
            && lent.is_none()
            && soldier.is_some()
            && turn.apply(Command::GoTo(unit, to.0, to.1));
        if going {
            lent = Some(unit);
        } else {
            e.scout = None;
        }
    }
    let orders = Orders { guard, scout: lent };
    if orders != Orders::default() {
        let tile = guard.map_or("-".into(), |(x, y)| format!("{x},{y}"));
        let unit = lent.map_or("-".into(), |id| id.get().to_string());
        turn.trace("border_order", &format!("guard={tile} scout={unit}"));
    }
    orders
}

#[cfg(test)]
mod tests;
