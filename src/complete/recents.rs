//! Recently visited directories from the session stack.

use std::path::PathBuf;

use super::complete_session_paths;

pub fn complete(session: Option<&str>, query: Option<&str>) -> Vec<PathBuf> {
    complete_session_paths(session, query, |stack| stack.undo)
}

#[cfg(test)]
mod tests {
    use super::complete;

    #[test]
    fn missing_session_returns_empty() {
        assert!(complete(None, None).is_empty());
    }
}
