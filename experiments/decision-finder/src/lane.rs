//! The player of a lane: the seat's own player, from its own notes and its own view, with at
//! most one order it did not give itself.

use border_recipes::recipes::Recipes;
use civcraft_agents::border::{
    Answer, Directed, Horizon, PassThrough, Question, Strategist, Weigh, evidence::Record,
};
use civcraft_sim::agent_api::{
    AgentEntry, AgentId, AgentMemory, AgentRegistry, CityId, Command, Production, Prompt,
    SeatAgent, SeatTurn, SeatView, UnitKind,
};
use std::sync::atomic::{AtomicU32, Ordering};

/// The other orders for a city in danger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// One more defender for the city from now on, as `border::Stance::Guard` asks for.
    Send,
    /// Buy the best defender the city can build, this turn.
    Hire,
    Both,
}

impl Order {
    pub const ALL: [Self; 3] = [Self::Send, Self::Hire, Self::Both];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Send => "send a defender",
            Self::Hire => "buy a defender",
            Self::Both => "send one and buy one",
        }
    }
}

/// An order for a city, given on one turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Given {
    pub order: Order,
    pub city: CityId,
    pub turn: u32,
}

struct Ordered<S> {
    player: S,
    given: Option<Given>,
}

impl<S: Strategist> Strategist for Ordered<S> {
    fn decide(&self, question: &Question) -> Answer {
        self.player.decide(question)
    }

    fn imagines(&self) -> bool {
        self.player.imagines()
    }

    fn weighs(&self) -> bool {
        self.player.weighs()
    }

    fn chances(&self, record: &Record, units: usize) -> [u8; 3] {
        self.player.chances(record, units)
    }

    fn guards(&self, view: &SeatView<'_>) -> Option<CityId> {
        let given = self.given.filter(|g| g.order != Order::Hire)?;
        (view.turn() >= given.turn).then_some(given.city)
    }
}

/// The last turn the seat played.
pub type Seen = AtomicU32;

struct Lane<S> {
    player: Directed<Ordered<S>>,
    given: Option<Given>,
    seen: &'static Seen,
}

impl<S: Strategist> SeatAgent for Lane<S> {
    fn configure_profile(
        &self,
        memory: &mut AgentMemory,
        source: Option<&str>,
    ) -> Result<Option<serde_json::Value>, String> {
        self.player.configure_profile(memory, source)
    }

    fn take_turn(&self, turn: &mut SeatTurn<'_>) {
        let now = turn.view().turn();
        self.player.take_turn(turn);
        self.seen.store(now, Ordering::Relaxed);
        let hires = |g: &Given| g.order != Order::Send && g.turn == now;
        if let Some(given) = self.given.filter(hires) {
            hire(turn, given.city);
        }
    }

    fn answer(&self, view: &SeatView<'_>, memory: &mut AgentMemory, prompt: &Prompt) -> Command {
        self.player.answer(view, memory, prompt)
    }
}

fn defends(kind: UnitKind) -> bool {
    kind.is_military()
        && !kind.is_naval()
        && !kind.is_fixed_wing_aircraft()
        && kind.stats().defense > 0
}

/// Buys the strongest defender on the city's menu, or leaves the city as it was.
fn hire(turn: &mut SeatTurn<'_>, city: CityId) {
    let cities = turn.view().cities();
    let Some(ours) = cities.iter().find(|c| c.id == city) else {
        return;
    };
    let unit = |p: &Production| match p {
        Production::Unit(kind) if defends(*kind) => Some(*kind),
        _ => None,
    };
    let best = ours.build_choices.iter().chain([&ours.production]);
    let best = best.filter_map(unit).max_by_key(|k| {
        let stats = k.stats();
        (stats.defense, -stats.cost)
    });
    let Some(best) = best.map(Production::Unit) else {
        return;
    };
    let before = ours.production;
    if before != best && !turn.apply(Command::Produce(city, best)) {
        return;
    }
    if !turn.apply(Command::RushProduction(city)) && before != best {
        turn.apply(Command::Produce(city, before));
    }
}

/// The registry in which agent `id` plays as it always does, except for the order `given`.
/// `None` for a player whose turns this crate cannot wrap.
///
/// The game wants its agents to live as long as the program, so every lane leaks a few bytes.
#[must_use]
pub fn registry(id: AgentId, given: Option<Given>) -> Option<(AgentRegistry, &'static Seen)> {
    let seen: &'static Seen = Box::leak(Box::default());
    fn lane<S: Strategist + 'static>(
        player: S,
        given: Option<Given>,
        seen: &'static Seen,
    ) -> &'static dyn SeatAgent {
        Box::leak(Box::new(Lane {
            player: Directed(Ordered { player, given }),
            given,
            seen,
        }))
    }
    let (name, agent) = match id.0 {
        // The pass-through plays exactly as the Director does.
        3 => ("sonata-director", lane(PassThrough, given, seen)),
        4 => ("sonata-passthrough", lane(PassThrough, given, seen)),
        5 => ("sonata-horizon", lane(Horizon, given, seen)),
        6 => ("sonata-recipes", lane(Recipes, given, seen)),
        8 => ("sonata-weigh", lane(Weigh, given, seen)),
        _ => return None,
    };
    let entries = Box::leak(Box::new([AgentEntry { id, name, agent }]));
    Some((AgentRegistry::new(entries), seen))
}
