use std::fs;
use std::path::PathBuf;

use dx::complete::{self, CompletionMode};
use dx::config::AppConfig;
use dx::menu::{self, MenuMode};
use dx::resolve::{BookmarkSource, ResolveError, ResolveQuery, Resolver};
use dx::stacks::SessionStack;

#[derive(Debug)]
struct WorkBookmark(PathBuf);

impl BookmarkSource for WorkBookmark {
    fn get(&self, name: &str) -> Option<PathBuf> {
        (name == "work").then(|| self.0.clone())
    }

    fn prefix_matches(&self, prefix: &str, case_sensitive: bool) -> Vec<PathBuf> {
        let prefix = if case_sensitive {
            prefix.to_owned()
        } else {
            prefix.to_ascii_lowercase()
        };
        if "work".starts_with(&prefix) {
            vec![self.0.clone()]
        } else {
            vec![]
        }
    }
}

#[test]
fn custom_bookmarks_resolve_exact_names_and_complete_prefixes() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let target = cwd.join("projects");
    fs::create_dir(&target).unwrap();
    let resolver = Resolver::with_bookmarks(AppConfig::default(), WorkBookmark(target.clone()));
    let result = resolver.resolve(ResolveQuery { raw: "work", cwd }).unwrap();
    assert_eq!(result.path, target);
    let matches = resolver.collect_completion_candidates_with_limit_and_cwd("wo", None, Some(cwd));
    assert_eq!(matches.paths, [target]);
}

#[test]
fn ambiguous_paths_can_be_selected_from_menu_candidates() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let sample = cwd.join("projects/sample");
    let sandbox = cwd.join("projects/sandbox");
    fs::create_dir_all(&sample).unwrap();
    fs::create_dir(&sandbox).unwrap();
    let resolver = Resolver::without_bookmarks(AppConfig::default());
    let query = |raw| ResolveQuery { raw, cwd };
    assert_eq!(resolver.resolve(query("p/sam")).unwrap().path, sample);
    assert!(matches!(
        resolver.resolve(query("p/s")),
        Err(ResolveError::Ambiguous { .. })
    ));
    let mode = MenuMode::completion(CompletionMode::Paths);
    let candidates =
        menu::source_candidates_with_meta(&resolver, mode, Some("p/s"), None, Some(cwd), None);
    assert_eq!(candidates.paths, [sample, sandbox.clone()]);
    assert_eq!(
        complete::select_candidate(&candidates.paths, Some("2")).unwrap(),
        sandbox
    );
}

#[test]
fn session_history_round_trips_in_memory() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().to_owned();
    let second = first.join("projects");
    fs::create_dir(&second).unwrap();
    let mut stack = SessionStack::default();
    stack.push(first.clone()).unwrap();
    stack.push(second.clone()).unwrap();
    assert_eq!(stack.undo().unwrap(), first);
    assert_eq!(stack.redo().unwrap(), second);
}
