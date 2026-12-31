//! The model behind graph-flow-lance's seam: Rig, with the key from the environment.

use crate::flow::Voices;
use async_trait::async_trait;
use commentary::Voice;
use graph_flow::{GraphError, Result};
use graph_flow_lance::Completion;
use rig::agent::Agent;
use rig::client::{CompletionClient, ProviderClient};
use rig::completion::Prompt;
use rig::providers::anthropic;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Tokens in and out.
#[derive(Default)]
pub struct Used(pub AtomicU64, pub AtomicU64);

struct Live {
    agent: Agent<anthropic::completion::CompletionModel>,
    used: Arc<Used>,
}

#[async_trait]
impl Completion for Live {
    async fn complete(&self, prompt: String) -> Result<String> {
        let answer = self.agent.prompt(prompt).extended_details().await;
        let answer = answer.map_err(|e| GraphError::TaskExecutionFailed(e.to_string()))?;
        self.used
            .0
            .fetch_add(answer.usage.input_tokens, Ordering::Relaxed);
        self.used
            .1
            .fetch_add(answer.usage.output_tokens, Ordering::Relaxed);
        Ok(answer.output)
    }
}

/// Both voices, answered by `model`.
///
/// # Errors
/// Without `ANTHROPIC_API_KEY`.
pub fn live(model: &str) -> std::result::Result<(Voices, Arc<Used>), String> {
    let client = anthropic::Client::from_env().map_err(|e| e.to_string())?;
    let used = Arc::new(Used::default());
    let voice = |voice: Voice| -> Arc<dyn Completion> {
        let agent = client.agent(model).preamble(&voice.instructions());
        Arc::new(Live {
            agent: agent.max_tokens(4000).build(),
            used: used.clone(),
        })
    };
    let voices = Voices {
        companion: voice(Voice::Companion),
        coach: voice(Voice::Coach),
    };
    Ok((voices, used))
}

/// No model: every comment is the plain one.
#[must_use]
pub fn silent() -> Voices {
    struct Silent;
    #[async_trait]
    impl Completion for Silent {
        async fn complete(&self, _: String) -> Result<String> {
            Err(GraphError::TaskExecutionFailed(
                "no model was asked for".into(),
            ))
        }
    }
    Voices {
        companion: Arc::new(Silent),
        coach: Arc::new(Silent),
    }
}
