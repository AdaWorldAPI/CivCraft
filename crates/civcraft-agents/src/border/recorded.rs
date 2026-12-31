//! The choice made by a language model, replayed from a file. The file says
//! where its replies came from. A prompt it does not hold gets no answer: the
//! Director's rule stands, and the choice is reported as a fallback.

use super::evidence::Sight;
use super::{Answer, LEADS, Question, Reply, Stance, Strategist};
use serde::Deserialize;
use std::fmt::Write;

/// The units a prompt names; the rest are counted.
const NAMED_UNITS: usize = 4;

/// The file's text, read again for every question, as an agent keeps nothing.
pub struct Recorded(pub &'static str);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    /// `authored` (written by hand) or `model` (a real reply).
    provenance: String,
    provider: String,
    model: String,
    settings: String,
    prompt_version: u32,
    #[serde(default)]
    exchange: Vec<Exchange>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    prompt: String,
    /// The reply's text; missing while the reply is outstanding.
    reply: Option<String>,
}

pub const PROMPT_VERSION: u32 = 1;

/// Everything the model is shown. Two questions with the same text are the
/// same question to it, so the text is also the key of a recorded reply.
pub fn prompt_text(q: &Question) -> String {
    let mut text = format!(
        "Rival soldiers stand near one of your cities. You are at peace.\n\
         Sighting: {} turns ago. Units:",
        q.turn - q.opened
    );
    for t in q.units.iter().take(NAMED_UNITS) {
        let place = match t.sight {
            Sight::InSight => "in sight".into(),
            Sight::Unseen => format!(
                "out of sight for {} turns, whereabouts unknown",
                q.turn - t.seen
            ),
            Sight::Vacant => "not where last seen, whereabouts unknown".into(),
            Sight::Away => "seen away from the city".into(),
        };
        let _ = write!(text, " [{place}]");
    }
    let omitted = q.units.len().saturating_sub(NAMED_UNITS);
    let (h, quiet) = (q.record.hostile, q.record.quiet);
    let _ = write!(
        text,
        "\nUnits not listed: {omitted}\nEarlier visits followed by war within {} turns: {} of {}\n\
         Defenders in the city: {}\nExtra defender already ordered: {}\n",
        LEADS[1],
        h[1],
        h[1] + quiet[1],
        q.defenders,
        if q.guarded { "yes" } else { "no" },
    );
    if let Some(i) = q.imagined {
        let word = |held| if held { "holds" } else { "falls" };
        let _ = writeln!(
            text,
            "If they attacked now the city {} as it is and {} with one more defender.",
            word(i.follow_holds),
            word(i.guard_holds)
        );
    }
    let options: Vec<_> = q.options.iter().map(|s| s.name()).collect();
    let _ = write!(text, "Answer with one word: {}", options.join(", "));
    text
}

fn stance(reply: &str) -> Option<Stance> {
    let word = reply.trim().trim_end_matches('.').to_ascii_lowercase();
    [Stance::Follow, Stance::Scout, Stance::Guard]
        .into_iter()
        .find(|s| s.name() == word)
}

impl Strategist for Recorded {
    fn decide(&self, q: &Question) -> Answer {
        let none = |reason| Answer::new(Reply::Unavailable, reason);
        let Ok(file) = toml::from_str::<File>(self.0) else {
            return none("unreadable_record");
        };
        if file.prompt_version != PROMPT_VERSION {
            return none("other_prompt_version");
        }
        let asked = prompt_text(q);
        let Some(found) = file.exchange.iter().find(|e| e.prompt.trim() == asked) else {
            return none("no_recorded_reply");
        };
        let Some(reply) = &found.reply else {
            return Answer::new(Reply::Later, "reply_outstanding");
        };
        let mut answer = match stance(reply) {
            Some(stance) => Answer::new(Reply::Choose(stance), "recorded_reply"),
            None => none("reply_not_an_option"),
        };
        answer.steps = format!(
            "{}:{}:{}:{}",
            file.provenance, file.provider, file.model, file.settings
        );
        answer
    }

    fn imagines(&self) -> bool {
        true
    }
}
