//! A conversation about a lost city.
//!
//! `decision-finder` settles which order could have kept it. [`facts`] puts that into plain
//! sentences, [`flow`] is the conversation, a graph-flow graph that waits for the player,
//! `commentary` gives the voice its words and checks every answer, and [`model`] is the model
//! behind graph-flow-lance's `Completion`. What is said lives in [`talk`].

pub mod facts;
pub mod flow;
pub mod model;
pub mod talk;
