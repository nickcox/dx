//! Non-Unix builds can accept a unique match without a terminal. Returning
//! `None` otherwise lets the shell fall back to its own completion.

use super::{MenuOptions, MenuRequest, MenuResult};

pub fn select(mut request: MenuRequest<'_>, _options: &MenuOptions) -> Option<MenuResult> {
    request.take_single_match()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{MenuMode, action::TerminalState};
    use crate::resolve::CompletionCandidates;
    use std::path::Path;

    fn select_without_tui(limit: Option<usize>, names: &[&str]) -> Option<MenuResult> {
        let paths = names.iter().map(Into::into).collect();
        select(
            MenuRequest {
                candidates: CompletionCandidates::limited(paths, limit),
                query: "a",
                mode: MenuMode::File,
                cwd: Path::new("."),
                prompt_row: None,
                query_fn: Box::new(|_| panic!("no interactive input")),
            },
            &MenuOptions::default(),
        )
    }

    #[test]
    fn unavailable_menu_allows_fallback_instead_of_cancelling() {
        assert!(select_without_tui(None, &["a", "ab"]).is_none());
        assert!(select_without_tui(Some(1), &["a", "ab"]).is_none());
    }

    #[test]
    fn single_match_needs_no_interactive_menu() {
        assert!(matches!(
            select_without_tui(None, &["a"]),
            Some(MenuResult::Selected {
                terminal: TerminalState::Clean,
                geometry: None,
                ..
            })
        ));
    }
}
