use std::fs;
use std::path::PathBuf;

use dx::complete::{self, CompletionMode};
use dx::config::AppConfig;
use dx::menu::{self, MenuMode};
use dx::resolve::{BookmarkSource, ResolveError, ResolveQuery, Resolver};
use dx::stacks::SessionStack;

mod common;

fn run_fixture(root: &std::path::Path, test: &str) {
    let output = common::command(std::env::current_exe().unwrap())
        .current_dir(root)
        .env("DX_TEST_ROOT", root)
        .env("DX_BOOKMARKS_FILE", root.join("bookmarks.toml"))
        .env("XDG_RUNTIME_DIR", root)
        .args(["--ignored", "--exact", test, "--nocapture"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains(&format!("checked:{test}")));
}

fn fixture_root() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("DX_TEST_ROOT")?);
    if !root.is_absolute()
        || std::env::var_os("DX_BOOKMARKS_FILE")? != root.join("bookmarks.toml")
        || std::env::var_os("XDG_RUNTIME_DIR")? != root
    {
        return None;
    }
    let cwd = std::env::current_dir().ok()?.canonicalize().ok()?;
    (root.canonicalize().ok()? == cwd).then_some(root)
}

#[test]
fn stored_bookmarks_treat_a_corrupt_store_as_empty() {
    let temp = common::temp_dir("corrupt-store");
    fs::write(temp.path().join("bookmarks.toml"), "{ this is not toml").unwrap();
    run_fixture(temp.path(), "check_corrupt_store");
}

#[test]
#[ignore = "requires the parent bookmark fixture"]
fn check_corrupt_store() {
    let Some(root) = fixture_root() else { return };
    let resolver = Resolver::from_config(&AppConfig::default());
    assert!(matches!(
        resolver.resolve(ResolveQuery {
            raw: "work",
            cwd: &root
        }),
        Err(ResolveError::NotFound)
    ));
    assert!(
        resolver
            .collect_completion_candidates_with_limit_and_cwd("wo", None, Some(&root))
            .paths
            .is_empty()
    );
    println!("checked:check_corrupt_store");
}

#[test]
fn stored_bookmarks_read_the_store_only_once() {
    let temp = common::temp_dir("read-once");
    fs::create_dir(temp.path().join("projects")).unwrap();
    run_fixture(temp.path(), "check_cached_store");
}

#[test]
#[ignore = "requires the parent bookmark fixture"]
fn check_cached_store() {
    use std::io::Write;
    let Some(root) = fixture_root() else { return };
    let target = root.join("projects").canonicalize().unwrap();
    // Only remove a file this child created, never an inherited override.
    let store = "bookmarks.toml";
    let mut file = fs::File::create_new(store).unwrap();
    writeln!(
        file,
        "[bookmarks]\nwork = {}",
        serde_json::to_string(&target).unwrap()
    )
    .unwrap();
    drop(file);
    let resolver = Resolver::from_config(&AppConfig::default());
    let lookup = || {
        resolver
            .resolve(ResolveQuery {
                raw: "work",
                cwd: &root,
            })
            .unwrap()
            .path
    };
    assert_eq!(lookup(), target);
    fs::remove_file(store).unwrap();
    assert_eq!(lookup(), target);
    println!("checked:check_cached_store");
}

#[cfg(unix)]
#[test]
fn session_menu_limits_count_only_distinct_destinations_on_each_query() {
    let temp = common::temp_dir("menu-limits");
    let root = temp.path();
    let cwd = root.join("match-current");
    let alias = root.join("match-alias");
    fs::create_dir(&cwd).unwrap();
    std::os::unix::fs::symlink(&cwd, &alias).unwrap();
    let first = root.join("match-projects");
    let visits = vec![root.join("other"), first.clone(), first, alias, cwd.clone()];
    common::write_session(
        root,
        "limits",
        &SessionStack {
            cwd: Some(cwd),
            undo: visits.clone(),
            redo: visits,
        },
    );
    run_fixture(root, "check_menu_limits");
}

#[cfg(unix)]
#[test]
#[ignore = "requires the parent session fixture"]
fn check_menu_limits() {
    use dx::complete::StackDirection;
    let Some(root) = fixture_root() else { return };
    let cwd = root.join("match-current");
    let first = root.join("match-projects");
    let second = root.join("other");
    let resolver = Resolver::without_bookmarks(AppConfig::default());
    for mode in [
        CompletionMode::Recents,
        CompletionMode::Stack(StackDirection::Back),
        CompletionMode::Stack(StackDirection::Forward),
    ] {
        let query = |text, limit| {
            menu::source_candidates_with_meta(
                &resolver,
                MenuMode::completion(mode),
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
        let refined = query(Some(&root.join("match-").to_string_lossy()), 1);
        assert_eq!(refined.paths, std::slice::from_ref(&first));
        assert!(!refined.has_more);
    }
    println!("checked:check_menu_limits");
}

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
