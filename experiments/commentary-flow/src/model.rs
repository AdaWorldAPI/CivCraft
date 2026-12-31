//! The model behind the voices: Rig, asked through graph-flow, with the key from the
//! environment.

use crate::flow::Voices;
use async_trait::async_trait;
use commentary::Voice;
use graph_flow::llm::{ask, connection};
use graph_flow::{GraphError, Result};
use graph_flow_lance::Completion;
use rig::http_client::ReqwestClient;
use rig::providers::anthropic::AnthropicConfig;
use rig::{Agent, ModelExt};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// Tokens in and out, as far as the provider reports them.
#[derive(Default)]
pub struct Used(pub AtomicU64, pub AtomicU64);

/// The most tokens of one answer, thinking included.
const MOST: u64 = 4000;
const PATIENCE: Duration = Duration::from_secs(60);

/// Every Rig agent is a `Completion` already; this one also counts.
struct Counted {
    agent: Agent,
    used: Arc<Used>,
}

#[async_trait]
impl Completion for Counted {
    async fn complete(&self, prompt: String) -> Result<String> {
        let (text, answer) = ask(&self.agent, prompt, Vec::new()).await?;
        let Used(input, output) = &*self.used;
        input.fetch_add(answer.usage.input_tokens.unwrap_or(0), Ordering::Relaxed);
        output.fetch_add(answer.usage.output_tokens.unwrap_or(0), Ordering::Relaxed);
        Ok(text)
    }
}

/// Both voices, answered by `model`.
///
/// # Errors
/// Without `ANTHROPIC_API_KEY`, or without certificates to connect with.
pub fn live(model: &str) -> std::result::Result<(Voices, Arc<Used>), String> {
    let http = ReqwestClient::from(connection(PATIENCE)?);
    let client = AnthropicConfig::from_env().map_err(|e| e.to_string())?;
    let client = client.connect(http);
    let used = Arc::new(Used::default());
    let voice = |voice: Voice| -> Arc<dyn Completion> {
        let agent = client.completion(model).instruct(voice.instructions());
        Arc::new(Counted {
            agent: agent.max_tokens(MOST).build(),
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
