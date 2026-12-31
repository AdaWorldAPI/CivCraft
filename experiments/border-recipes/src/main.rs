//! The headless runner with two more players: `sonata-recipes`
//! ("lance-graph") and `sonata-recorded` (a language model's replies from a file).

mod recipes;

use civcraft_agents::{
    AGENTS,
    border::{Directed, Recorded},
};
use civcraft_sim::agent_api::{AgentEntry, AgentId, AgentRegistry};

/// The crate's players plus these two. `AgentEntry` is not `Copy` and some of
/// the agent types are private, so the entries are copied field by field at
/// start-up and leaked once.
fn registry() -> AgentRegistry {
    let mut entries: Vec<AgentEntry> = AGENTS
        .entries()
        .iter()
        .map(|e| AgentEntry {
            id: e.id,
            name: e.name,
            agent: e.agent,
        })
        .collect();
    entries.push(AgentEntry {
        id: AgentId(6),
        name: "sonata-recipes",
        agent: &Directed(recipes::Recipes),
    });
    // Replies from a file, for `border-crossing` only. The report names their
    // provenance; this file's were written by hand.
    entries.push(AgentEntry {
        id: AgentId(7),
        name: "sonata-recorded",
        agent: &Directed(Recorded(include_str!(
            "../../../data/agents/border/recorded-crossing.toml"
        ))),
    });
    AgentRegistry::new(Box::leak(entries.into_boxed_slice()))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    civcraft_headless::run_headless_cli(&args, registry())
}
