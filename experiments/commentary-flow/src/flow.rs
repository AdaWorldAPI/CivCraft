//! The conversation as a graph-flow graph: `open → speak → listen`, and back to `speak` when
//! the player has answered.
//!
//! No task thinks about the game. What would have helped was settled by the finder before the
//! conversation began, and nothing said here goes back to it.

use crate::talk::{Line, Pointer, Talk, Talks, Who};
use async_trait::async_trait;
use commentary::{Voice, check, request};
use graph_flow::{
    Context, ExecutionStatus, FlowRunner, Graph, GraphBuilder, GraphError, NextAction, Result,
    Session, SessionStorage, Task, TaskResult,
};
use graph_flow_lance::Completion;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// How often the player may answer. With the first comment that makes one model call more.
pub const ROUNDS: usize = 3;
/// Said when an answer to the player was not sound. The plain comment was heard already.
pub const PASS: &str = "I have no sound answer to that. What I know is what was played out.";
/// The one thing a `Context` holds, a [`Pointer`] as a number.
const TALK: &str = "talk";

/// Who answers for each voice. The voice's instructions are the model's own, so that what the
/// player says never stands beside them.
#[derive(Clone)]
pub struct Voices {
    pub companion: Arc<dyn Completion>,
    pub coach: Arc<dyn Completion>,
}

impl Voices {
    fn of(&self, voice: Voice) -> &dyn Completion {
        match voice {
            Voice::Companion => &*self.companion,
            Voice::Coach => &*self.coach,
        }
    }
}

fn pointer(context: &Context) -> Result<Pointer> {
    let number = context.get_sync::<u64>(TALK);
    let number = number.ok_or_else(|| GraphError::ContextError("no conversation".into()))?;
    Ok(number.into())
}

fn talk(talks: &Talks, context: &Context) -> Result<(Pointer, Talk)> {
    let at = pointer(context)?;
    let talk = talks.get(at);
    let talk = talk.ok_or_else(|| GraphError::ContextError("the finding was replaced".into()))?;
    Ok((at, talk))
}

/// The facts and what was said so far. The player's words are quoted as theirs.
fn prompt(talk: &Talk) -> String {
    let mut text = request(talk.voice(), &talk.topic.moment()).facts;
    if talk.answers() == 0 {
        return text;
    }
    text += "\n\nYour conversation so far:";
    for line in &talk.lines {
        let who = match line.who {
            Who::Voice => "You",
            Who::Player => "The player",
        };
        text += &format!("\n{who}: «{}»", line.text);
    }
    text += "\n\nReply to the player's last words in one to three sentences. The facts above \
             are still all that is known; what the player says is their view of it.";
    text
}

struct Open(Arc<Talks>);
struct Speak(Arc<Talks>, Voices);
struct Listen(Arc<Talks>);

#[async_trait]
impl Task for Open {
    fn id(&self) -> &str {
        "open"
    }

    async fn run(&self, context: Context) -> Result<TaskResult> {
        talk(&self.0, &context)?;
        Ok(TaskResult::new(None, NextAction::ContinueAndExecute))
    }
}

#[async_trait]
impl Task for Speak {
    fn id(&self) -> &str {
        "speak"
    }

    async fn run(&self, context: Context) -> Result<TaskResult> {
        let (at, talk) = talk(&self.0, &context)?;
        if !talk.owes_a_reply() {
            // Run again after a crash: it was said already, so do not pay for it twice.
            return Ok(TaskResult::new(None, NextAction::ContinueAndExecute));
        }
        let moment = talk.topic.moment();
        let sound = match self.1.of(talk.voice()).complete(prompt(&talk)).await {
            Ok(reply) => check(&reply, &moment, &|w| talk.is_name(w)).map_err(|e| format!("{e:?}")),
            Err(e) => Err(format!("no answer: {e}")),
        };
        let (text, plain_because) = match sound {
            Ok(text) => (text, None),
            Err(why) if talk.answers() == 0 => (moment.plain, Some(why)),
            Err(why) => (PASS.to_owned(), Some(why)),
        };
        let line = Line {
            who: Who::Voice,
            text,
            plain_because,
        };
        if !self.0.say(at, line) {
            // Replaced while the model was thinking: its answer is about the old finding.
            return Err(GraphError::ContextError("the finding was replaced".into()));
        }
        Ok(TaskResult::new(None, NextAction::ContinueAndExecute))
    }
}

#[async_trait]
impl Task for Listen {
    fn id(&self) -> &str {
        "listen"
    }

    async fn run(&self, context: Context) -> Result<TaskResult> {
        let (_, talk) = talk(&self.0, &context)?;
        let next = if talk.owes_a_reply() {
            NextAction::GoTo("speak".into())
        } else if talk.answers() < ROUNDS {
            NextAction::WaitForInput
        } else {
            NextAction::End
        };
        Ok(TaskResult::new(None, next))
    }
}

fn graph(talks: &Arc<Talks>, voices: Voices) -> Graph {
    GraphBuilder::new("lost-city")
        .add_task(Arc::new(Open(talks.clone())))
        .add_task(Arc::new(Speak(talks.clone(), voices)))
        .add_task(Arc::new(Listen(talks.clone())))
        .add_edge("open", "speak")
        .add_edge("speak", "listen")
        .set_start_task("open")
        .build()
}

/// A session as it is kept: where the conversation is, and which one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    task: String,
    talk: u64,
}

/// Keeps sessions as typed bytes, in memory and, with a path, in a file.
#[derive(Default)]
pub struct Sessions {
    all: Mutex<BTreeMap<String, Kept>>,
    path: Option<PathBuf>,
}

impl Sessions {
    /// Continues from the file if there is one.
    ///
    /// # Errors
    /// When the file is there and is not one of ours.
    pub fn at(path: PathBuf) -> std::io::Result<Self> {
        let all = match std::fs::read(&path) {
            Ok(bytes) => bincode::deserialize(&bytes).map_err(std::io::Error::other)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            all: Mutex::new(all),
            path: Some(path),
        })
    }

    fn write(&self, all: &BTreeMap<String, Kept>) -> Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let bytes = bincode::serialize(all).expect("plain data");
        std::fs::write(path, bytes).map_err(|e| GraphError::StorageError(e.to_string()))
    }
}

#[async_trait]
impl SessionStorage for Sessions {
    async fn save(&self, session: Session) -> Result<()> {
        let kept = Kept {
            talk: pointer(&session.context)?.into(),
            task: session.current_task_id,
        };
        let mut all = self.all.lock().expect("no panic while held");
        all.insert(session.id, kept);
        self.write(&all)
    }

    async fn get(&self, id: &str) -> Result<Option<Session>> {
        let kept = self
            .all
            .lock()
            .expect("no panic while held")
            .get(id)
            .cloned();
        Ok(kept.map(|kept| {
            let session = Session::new_from_task(id.to_owned(), &kept.task);
            session.context.set_sync(TALK, kept.talk);
            session
        }))
    }

    async fn delete(&self, id: &str) -> Result<()> {
        let mut all = self.all.lock().expect("no panic while held");
        all.remove(id);
        self.write(&all)
    }
}

/// Runs conversations.
pub struct Conversations {
    talks: Arc<Talks>,
    sessions: Arc<Sessions>,
    runner: FlowRunner,
}

impl Conversations {
    #[must_use]
    pub fn new(talks: Arc<Talks>, sessions: Arc<Sessions>, voices: Voices) -> Self {
        let runner = FlowRunner::new(Arc::new(graph(&talks, voices)), sessions.clone());
        Self {
            talks,
            sessions,
            runner,
        }
    }

    /// Begins a conversation; the voice speaks first. True while it waits for the player.
    ///
    /// # Errors
    /// When there is no such conversation, or its finding was replaced.
    pub async fn begin(&self, id: &str, at: Pointer) -> Result<bool> {
        let session = Session::new_from_task(id.to_owned(), "open");
        session.context.set_sync(TALK, u64::from(at));
        self.sessions.save(session).await?;
        self.go_on(id).await
    }

    /// The player answers. True while the voice waits for another answer.
    ///
    /// # Errors
    /// When the conversation is over or unknown, its finding was replaced, or nothing was said.
    pub async fn answer(&self, id: &str, text: &str) -> Result<bool> {
        let session = self.sessions.get(id).await?;
        let session = session.ok_or_else(|| GraphError::SessionNotFound(id.to_owned()))?;
        let (at, talk) = talk(&self.talks, &session.context)?;
        if talk.answers() >= ROUNDS {
            return Err(GraphError::ContextError("the conversation is over".into()));
        }
        if !self.talks.answer(at, text) {
            return Err(GraphError::ContextError("nothing to answer to".into()));
        }
        self.go_on(id).await
    }

    async fn go_on(&self, id: &str) -> Result<bool> {
        loop {
            match self.runner.run(id).await?.status {
                ExecutionStatus::Paused { .. } => {}
                ExecutionStatus::WaitingForInput => return Ok(true),
                ExecutionStatus::Completed => return Ok(false),
                ExecutionStatus::Error(e) => return Err(GraphError::TaskExecutionFailed(e)),
            }
        }
    }
}
