//! Candidates from one half of the session stack, for `dx back` and
//! `dx forward`.

use std::path::PathBuf;

use super::{StackDirection, complete_session_paths};

pub fn complete(
    session: Option<&str>,
    direction: StackDirection,
    query: Option<&str>,
) -> Vec<PathBuf> {
    complete_session_paths(session, query, |stack| match direction {
        StackDirection::Back => stack.undo,
        StackDirection::Forward => stack.redo,
    })
}
