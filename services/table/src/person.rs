//! A seat that a person plays. It is an agent's seat like any other, so the game shows it and
//! lets it do exactly what it shows and lets a computer player do. The person decides while
//! the table waits ([`Simulation::seat_session`]) and not in `take_turn`, which has nothing to do.
//!
//! [`Simulation::seat_session`]: civcraft_sim::scenario::Simulation::seat_session

use civcraft_agents::AGENTS;
use civcraft_sim::agent_api::{
    AgentEntry, AgentId, AgentMemory, AgentRegistry, Building, CaptureResponse, Command,
    Concessions, Pact, Production, Prompt, SeatAgent, SeatTurn, SeatView, TreatyOffer,
};

pub const PERSON: AgentId = AgentId(9);
/// Who plays a seat that no person took.
pub const COMPUTER: &str = "sonata-director";

struct Person;

/// Peace and nothing else.
#[must_use]
pub fn peace() -> TreatyOffer {
    TreatyOffer {
        vassalage: None,
        pact: Some(Pact::Peace),
        terms: [Concessions::default(), Concessions::default()],
    }
}

/// The notes are one byte with a bit for each seat that the person wants peace with.
#[must_use]
pub fn wants_peace(memory: &AgentMemory, with: usize) -> bool {
    memory.first().is_some_and(|seats| seats >> with & 1 == 1)
}

pub fn want_peace(memory: &mut AgentMemory, with: usize, wanted: bool) {
    let seats = memory.first().copied().unwrap_or(0);
    let bit = 1 << with;
    *memory = vec![if wanted { seats | bit } else { seats & !bit }];
}

impl SeatAgent for Person {
    fn configure_profile(
        &self,
        _memory: &mut AgentMemory,
        source: Option<&str>,
    ) -> Result<Option<serde_json::Value>, String> {
        match source {
            Some(_) => Err("a person has no profile".into()),
            None => Ok(None),
        }
    }

    fn take_turn(&self, _turn: &mut SeatTurn<'_>) {}

    /// Nobody is there to be asked while the round runs. What is answered here can be changed
    /// afterwards, or does nothing: the city makes money until the person chooses.
    fn answer(&self, view: &SeatView<'_>, memory: &mut AgentMemory, prompt: &Prompt) -> Command {
        match prompt {
            Prompt::ChooseProduction { city } => {
                Command::Produce(*city, Production::Building(Building::COINAGE))
            }
            Prompt::ChooseResearch => {
                let choices = view.research_choices().into_iter();
                let cheapest = choices.min_by_key(|&t| view.tech_cost(t));
                Command::Research(cheapest.unwrap_or_else(|| view.researching()))
            }
            Prompt::ChooseGovernment => {
                let first = view.available_governments().first().copied();
                Command::Government(first.unwrap_or_else(|| view.government()))
            }
            // Two people make peace by both asking for it.
            Prompt::DealOffered { from, offer }
                if *offer == peace() && wants_peace(memory, *from) =>
            {
                want_peace(memory, *from, false);
                Command::AcceptOffer(*from, offer.clone())
            }
            Prompt::DealOffered { from, .. } => Command::DeclineOffer(*from),
            Prompt::CaptureCity { .. } => Command::answer_capture(CaptureResponse::Keep),
            Prompt::FreeAdvance => {
                let choices = view.research_choices().into_iter();
                let dearest = choices.max_by_key(|&t| view.tech_cost(t));
                Command::ChooseFreeAdvance(dearest.unwrap_or_else(|| view.researching()))
            }
            Prompt::HoldElection => Command::HoldElection(false),
            _ => Command::Vote(None),
        }
    }
}

/// The game's own players and the person. An entry is not `Copy`, so they are copied once.
#[must_use]
pub fn registry() -> AgentRegistry {
    static ALL: std::sync::OnceLock<AgentRegistry> = std::sync::OnceLock::new();
    *ALL.get_or_init(|| {
        let own = AGENTS.entries().iter().map(|e| AgentEntry {
            id: e.id,
            name: e.name,
            agent: e.agent,
        });
        let person = AgentEntry {
            id: PERSON,
            name: "person",
            agent: &Person,
        };
        let all: Vec<AgentEntry> = own.chain([person]).collect();
        AgentRegistry::new(Box::leak(all.into_boxed_slice()))
    })
}
