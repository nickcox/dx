//! The interactive completion menu: candidate sourcing, the inline TUI, and the
//! JSON action protocol that tells the shell how to rewrite its buffer.
pub mod action;
pub mod buffer;
pub mod ls_colors;
pub mod mode;
pub mod tui;

use std::collections::HashSet;

use crate::complete::{
    self, CompletionMode, ancestors, filesystem::FilesystemCompletionKind, recents as recents_mode,
    stack as stack_mode,
};
use crate::frecency::ZoxideProvider;
use crate::resolve::{CompletionCandidates, Resolver};

pub use action::{MenuAction, TerminalGeometry, TerminalState};
pub use buffer::{
    ParsedBuffer, parse_buffer, parse_buffer_with_mode, parse_buffer_with_override_mode,
};
pub use mode::{MenuMode, QueryStyle};
pub use tui::{MenuOptions, MenuRequest, MenuResult};

/// Candidates for a mode and query, deduplicated.
///
/// Built-in modes reuse the same pipelines as `dx complete`, so the menu and
/// shell completion cannot disagree; mapped filesystem modes take an explicit
/// file-aware directory scan instead. The cwd itself is dropped only for the
/// modes that navigate away from it.
pub fn source_candidates_with_meta(
    resolver: &Resolver,
    mode: MenuMode,
    query: Option<&str>,
    session: Option<&str>,
    cwd: Option<&std::path::Path>,
    limit: Option<usize>,
) -> CompletionCandidates {
    // Filesystem sources can stop scanning at their own limit. For the other
    // modes we need to exclude the cwd before counting results.
    let (source_limit, menu_limit, excluded) = if mode.needs_cwd_filtering() {
        (None, limit, cwd)
    } else {
        (limit, None, None)
    };
    let raw_meta = match mode {
        MenuMode::Completion(CompletionMode::Paths) => resolver
            .collect_completion_candidates_with_limit_and_cwd(
                query.unwrap_or(""),
                source_limit,
                cwd,
            ),
        MenuMode::Completion(CompletionMode::Ancestors) => {
            CompletionCandidates::limited(ancestors::complete(query), source_limit)
        }
        MenuMode::Completion(CompletionMode::Frecents) => {
            let provider = ZoxideProvider::default();
            CompletionCandidates::limited(
                complete::complete_frecents(&provider, query),
                source_limit,
            )
        }
        MenuMode::Completion(CompletionMode::Recents) => {
            CompletionCandidates::limited(recents_mode::complete(session, query), source_limit)
        }
        MenuMode::Completion(CompletionMode::Stack(direction)) => CompletionCandidates::limited(
            stack_mode::complete(session, direction, query),
            source_limit,
        ),
        MenuMode::Path => complete::filesystem::complete(
            resolver,
            query,
            cwd,
            source_limit,
            FilesystemCompletionKind::Path,
        ),
        MenuMode::Directory => complete::filesystem::complete(
            resolver,
            query,
            cwd,
            source_limit,
            FilesystemCompletionKind::Directory,
        ),
        MenuMode::File => complete::filesystem::complete(
            resolver,
            query,
            cwd,
            source_limit,
            FilesystemCompletionKind::File,
        ),
    };

    filter_candidates(raw_meta, excluded, menu_limit)
}

fn filter_candidates(
    raw_meta: CompletionCandidates,
    excluded: Option<&std::path::Path>,
    limit: Option<usize>,
) -> CompletionCandidates {
    let canonical_cwd = excluded.and_then(|p| std::fs::canonicalize(p).ok());

    let mut seen = HashSet::new();
    let mut filtered = Vec::new();

    for p in raw_meta.paths {
        // Canonicalising costs ~12us per candidate. Only the cwd filter needs
        // it, and the modes that use it yield few candidates; the high-volume
        // filesystem modes leave `canonical_cwd` unset and dedup lexically.
        if let Some(ref ccwd) = canonical_cwd {
            let canonical = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if &canonical == ccwd {
                continue;
            }
        }
        if seen.insert(p.clone()) {
            if limit == Some(filtered.len()) {
                return CompletionCandidates {
                    paths: filtered,
                    has_more: true,
                };
            }
            filtered.push(p);
        }
    }

    CompletionCandidates {
        paths: filtered,
        has_more: raw_meta.has_more,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use crate::complete::CompletionMode;
    use crate::config::AppConfig;
    use crate::resolve::Resolver;
    use crate::test_support;

    use super::{MenuMode, source_candidates_with_meta};

    #[test]
    fn duplicate_results_do_not_hide_later_paths_or_imply_overflow() {
        let ranked = ["b", "b", "a", "a", "c"];
        for limit in [1, 2] {
            for extra in [0, 1] {
                let paths = ranked[..2 * limit + extra]
                    .iter()
                    .map(PathBuf::from)
                    .collect();
                let raw = super::CompletionCandidates::limited(paths, None);
                let result = super::filter_candidates(raw, None, Some(limit));
                assert_eq!(
                    result.paths,
                    [PathBuf::from("b"), PathBuf::from("a")][..limit]
                );
                assert_eq!(result.has_more, extra == 1);
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn session_menu_limits_count_only_distinct_destinations_on_each_query() {
        use crate::complete::StackDirection;
        use crate::stacks::{SessionStack, storage};

        let temp = test_support::temp_dir("menu-limits");
        let mut process = test_support::ScopedProcess::new();
        process.set("XDG_RUNTIME_DIR", temp.path());
        let cwd = temp.path().join("match-current");
        let alias = temp.path().join("match-alias");
        fs::create_dir(&cwd).unwrap();
        std::os::unix::fs::symlink(&cwd, &alias).unwrap();
        let first = temp.path().join("match-projects");
        let second = temp.path().join("other");
        let visits = vec![
            second.clone(),
            first.clone(),
            first.clone(),
            alias,
            cwd.clone(),
        ];
        let stack = SessionStack {
            cwd: Some(cwd.clone()),
            undo: visits.clone(),
            redo: visits,
        };
        storage::write_session(&storage::ensure_session_dir().unwrap(), "limits", &stack).unwrap();
        let resolver = Resolver::without_bookmarks(AppConfig::default());
        for mode in [
            CompletionMode::Recents,
            CompletionMode::Stack(StackDirection::Back),
            CompletionMode::Stack(StackDirection::Forward),
        ] {
            let query = |text, limit| {
                source_candidates_with_meta(
                    &resolver,
                    MenuMode::Completion(mode),
                    text,
                    Some("limits"),
                    Some(&cwd),
                    Some(limit),
                )
            };
            let one = query(None, 1);
            assert_eq!(one.paths, std::slice::from_ref(&first));
            assert!(one.has_more);
            let two = query(None, 2);
            assert_eq!(two.paths, [first.clone(), second.clone()]);
            assert!(!two.has_more);
            let refined = query(Some("match-"), 1);
            assert_eq!(refined.paths, std::slice::from_ref(&first));
            assert!(!refined.has_more);
        }
    }

    #[test]
    fn mixed_case_path_order_menu_paths_matches_completion_order() {
        let temp = test_support::temp_dir("menu-source-order-mixed-case-path-order");
        let cwd = temp.path().join("work");
        fs::create_dir_all(&cwd).expect("create cwd");

        fs::create_dir_all(temp.path().join("Calpha")).expect("create Calpha");
        fs::create_dir_all(temp.path().join("cAlpha")).expect("create cAlpha");
        fs::create_dir_all(temp.path().join("cbravo")).expect("create cbravo");

        let resolver = Resolver::without_bookmarks(AppConfig::default());

        let completion = resolver.collect_completion_candidates_with_limit_and_cwd(
            "../c",
            None,
            Some(cwd.as_path()),
        );
        let menu = source_candidates_with_meta(
            &resolver,
            MenuMode::Completion(CompletionMode::Paths),
            Some("../c"),
            None,
            Some(cwd.as_path()),
            None,
        );

        assert_eq!(menu.paths, completion.paths);
    }

    #[cfg(unix)]
    #[test]
    fn mapped_path_root_slash_lists_root_without_cwd_children() {
        let temp = test_support::temp_dir("menu-source-order-mapped-root-slash");
        let cwd = temp.path().join("work");
        fs::create_dir_all(&cwd).expect("create cwd");
        let cwd_only = cwd.join("cwd-only-marker");
        fs::write(&cwd_only, "marker").expect("create cwd marker");

        let resolver = Resolver::without_bookmarks(AppConfig::default());
        let candidates = source_candidates_with_meta(
            &resolver,
            MenuMode::Path,
            Some("/"),
            None,
            Some(cwd.as_path()),
            None,
        );

        assert!(
            candidates
                .paths
                .iter()
                .all(|path| path.parent() == Some(PathBuf::from("/").as_path()))
        );
        assert!(!candidates.paths.contains(&cwd_only));
        assert!(!candidates.paths.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn mapped_path_rooted_prefix_filters_root_without_cwd_children() {
        let temp = test_support::temp_dir("menu-source-order-mapped-root-prefix");
        let cwd = temp.path().join("work");
        fs::create_dir_all(&cwd).expect("create cwd");
        let cwd_only = cwd.join("Users-local-marker");
        fs::write(&cwd_only, "marker").expect("create cwd marker");

        let resolver = Resolver::without_bookmarks(AppConfig::default());
        let candidates = source_candidates_with_meta(
            &resolver,
            MenuMode::Path,
            Some("/U"),
            None,
            Some(cwd.as_path()),
            None,
        );

        assert!(
            candidates
                .paths
                .iter()
                .all(|path| path.parent() == Some(PathBuf::from("/").as_path()))
        );
        assert!(candidates.paths.iter().all(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase().starts_with('u'))
                .unwrap_or(false)
        }));
        assert!(!candidates.paths.contains(&cwd_only));
    }

    #[test]
    fn mapped_path_empty_query_still_lists_cwd_children() {
        let temp = test_support::temp_dir("menu-source-order-mapped-empty-cwd");
        let cwd = temp.path().join("work");
        fs::create_dir_all(&cwd).expect("create cwd");
        let cwd_only = cwd.join("cwd-only-marker");
        fs::write(&cwd_only, "marker").expect("create cwd marker");

        let resolver = Resolver::without_bookmarks(AppConfig::default());
        let candidates = source_candidates_with_meta(
            &resolver,
            MenuMode::Path,
            Some(""),
            None,
            Some(cwd.as_path()),
            None,
        );

        assert!(candidates.paths.contains(&cwd_only));
    }

    #[test]
    fn mapped_path_bare_query_still_filters_cwd_children() {
        let temp = test_support::temp_dir("menu-source-order-mapped-bare-cwd");
        let cwd = temp.path().join("work");
        fs::create_dir_all(&cwd).expect("create cwd");
        let matching = cwd.join("src-local-marker");
        let nonmatching = cwd.join("other-marker");
        fs::write(&matching, "marker").expect("create matching marker");
        fs::write(&nonmatching, "marker").expect("create nonmatching marker");

        let resolver = Resolver::without_bookmarks(AppConfig::default());
        let candidates = source_candidates_with_meta(
            &resolver,
            MenuMode::Path,
            Some("src"),
            None,
            Some(cwd.as_path()),
            None,
        );

        assert!(candidates.paths.contains(&matching));
        assert!(!candidates.paths.contains(&nonmatching));
    }

    #[cfg(unix)]
    #[test]
    fn mapped_path_query_preserves_whitespace() {
        let temp = test_support::temp_dir("menu-mapped-whitespace");
        let cwd = temp.path().join("work");
        let child = cwd.join(" project ").join("source");
        fs::create_dir_all(&child).expect("create whitespace path");

        let resolver = Resolver::without_bookmarks(AppConfig::default());
        let candidates = source_candidates_with_meta(
            &resolver,
            MenuMode::Path,
            Some(" project /s"),
            None,
            Some(cwd.as_path()),
            None,
        );

        assert!(candidates.paths.contains(&child));
    }

    #[cfg(windows)]
    #[test]
    fn mapped_path_query_accepts_backslash_separator() {
        let temp = test_support::temp_dir("menu-mapped-backslash");
        let cwd = temp.path().join("work");
        let child = cwd.join("project").join("source");
        fs::create_dir_all(&child).expect("create nested path");

        let resolver = Resolver::without_bookmarks(AppConfig::default());
        let candidates = source_candidates_with_meta(
            &resolver,
            MenuMode::Path,
            Some(r"project\s"),
            None,
            Some(cwd.as_path()),
            None,
        );

        assert!(candidates.paths.contains(&child));
    }
}
