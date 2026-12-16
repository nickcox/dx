mod common;

use std::fs;
use std::path::PathBuf;

use dx::config::AppConfig;
use dx::resolve::{BookmarkSource, ResolveError, ResolveQuery, Resolver};

#[test]
fn home_paths_take_precedence_over_cwd_and_configured_roots() {
    let temp = common::temp_dir("home-prefix");
    let home = temp.path().join("home");
    let cwd = temp.path().join("cwd");
    let root = temp.path().join("configured");
    for base in [&home, &cwd, &root] {
        fs::create_dir_all(base.join("projects/source")).unwrap();
        fs::create_dir(base.join("work")).unwrap();
    }
    fs::create_dir_all(root.join("no-home-hit/project")).unwrap();
    let run = |args: &[&str]| {
        common::dx()
            .current_dir(&cwd)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("DX_SEARCH_ROOTS", "../configured")
            .args(args)
            .output()
            .unwrap()
    };
    for (args, expected) in [
        (&["resolve", "~"][..], home.clone()),
        (&["resolve", "~/work"], home.join("work")),
        (&["resolve", "~/pr/so"], home.join("projects/source")),
        (
            &["complete", "paths", "~/pr/so"],
            home.join("projects/source"),
        ),
    ] {
        let output = run(args);
        assert!(output.status.success(), "{output:?}");
        common::assert_same_path(String::from_utf8(output.stdout).unwrap().trim(), expected);
    }
    let output = run(&["complete", "paths", "~/no-home-hit/pro"]);
    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty());
}

#[test]
fn explicit_prefixes_and_missing_home() {
    let temp = common::temp_dir("explicit-bookmark");
    let cwd = temp.path().join("cwd");
    fs::create_dir(&cwd).unwrap();
    for case in ["existing", "missing"] {
        let home = temp.path().join(case);
        if case == "existing" {
            fs::create_dir(&home).unwrap();
        }
        let output = common::command(std::env::current_exe().unwrap())
            .current_dir(&cwd)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("DX_TEST_HOME_CASE", case)
            .args(["--ignored", "--exact", "home_resolver_child", "--nocapture"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains(&format!("checked home: {case}")));
    }
}

#[test]
#[ignore = "run by explicit_prefixes_and_missing_home with a fixture home"]
fn home_resolver_child() {
    // A real bookmark cannot match a name such as ~/work.
    #[derive(Debug)]
    struct AlwaysBookmarked(PathBuf);
    impl BookmarkSource for AlwaysBookmarked {
        fn get(&self, _: &str) -> Option<PathBuf> {
            Some(self.0.clone())
        }
        fn prefix_matches(&self, _: &str, _: bool) -> Vec<PathBuf> {
            vec![self.0.clone()]
        }
    }
    let case = std::env::var("DX_TEST_HOME_CASE").unwrap();
    let cwd = std::env::current_dir().unwrap();
    match case.as_str() {
        "missing" => {
            let resolver = Resolver::without_bookmarks(AppConfig::default());
            let err = resolver
                .resolve(ResolveQuery {
                    raw: "~/",
                    cwd: &cwd,
                })
                .unwrap_err();
            assert!(matches!(err, ResolveError::PathNotFound(_)));
        }
        "existing" => {
            let resolver =
                Resolver::with_bookmarks(AppConfig::default(), AlwaysBookmarked(cwd.clone()));
            for raw in ["./work", "../work", "~/work"] {
                assert!(
                    matches!(
                        resolver.resolve(ResolveQuery { raw, cwd: &cwd }),
                        Err(ResolveError::NotFound)
                    ),
                    "{raw}"
                );
                assert!(
                    resolver
                        .collect_completion_candidates_with_limit_and_cwd(raw, None, Some(&cwd))
                        .paths
                        .is_empty(),
                    "{raw}"
                );
            }
        }
        _ => panic!("unexpected home case"),
    }
    println!("checked home: {case}");
}

#[test]
fn outputs_single_absolute_path_on_success() {
    let cwd = common::temp_dir("cli-success");
    let child = cwd.path().join("src");
    fs::create_dir_all(&child).expect("create child");

    let output = common::dx()
        .arg("resolve")
        .arg("src")
        .current_dir(cwd.path())
        .output()
        .expect("run dx");

    assert!(output.status.success());
    common::assert_same_path(String::from_utf8_lossy(&output.stdout).trim(), &child);
    assert!(String::from_utf8_lossy(&output.stderr).trim().is_empty());
}

#[test]
fn returns_non_zero_with_empty_stdout_on_not_found() {
    let cwd = common::temp_dir("cli-not-found");

    let output = common::dx()
        .arg("resolve")
        .arg("missing")
        .current_dir(cwd.path())
        .output()
        .expect("run dx");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).trim().is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unable to resolve query"));
}

#[test]
fn explicit_missing_config_stops_resolver_commands() {
    let cwd = common::temp_dir("cli-missing-config");
    let output = common::dx()
        .args(["resolve", "missing"])
        .env("DX_CONFIG", cwd.path().join("missing.toml"))
        .current_dir(cwd.path())
        .output()
        .expect("run dx");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("explicit config file does not exist")
    );
}

#[test]
fn relative_roots_return_absolute_paths_from_file_and_env() {
    let cwd = common::temp_dir("relative-roots");
    let child = cwd.path().join("roots/example-process");
    fs::create_dir_all(&child).unwrap();
    let config = cwd.path().join("config.toml");
    fs::write(&config, "search_roots = ['roots', '.', './']").unwrap();
    for from_env in [false, true] {
        for args in [&["resolve", "exa"][..], &["complete", "paths", "exa"]] {
            let mut cmd = common::dx();
            if from_env {
                cmd.env(
                    "DX_SEARCH_ROOTS",
                    std::env::join_paths(["roots", ".", "./"]).unwrap(),
                );
            } else {
                cmd.env("DX_CONFIG", &config);
            }
            let output = cmd.current_dir(cwd.path()).args(args).output().unwrap();
            assert!(output.status.success(), "{output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(
                std::path::Path::new(stdout.trim()).is_absolute(),
                "{stdout}"
            );
            common::assert_same_path(stdout.trim(), &child);
        }
    }
}

#[test]
fn list_mode_returns_candidates_for_ambiguity() {
    let cwd = common::temp_dir("cli-list");
    let root = cwd.path().join("root");
    fs::create_dir_all(root.join("proj/alpha")).expect("create proj alpha");
    fs::create_dir_all(root.join("prod/alpha")).expect("create prod alpha");

    let output = common::dx()
        .arg("resolve")
        .arg("--list")
        .arg("pro/al")
        .env("DX_SEARCH_ROOTS", root.display().to_string())
        .current_dir(cwd.path())
        .output()
        .expect("run dx");

    // Candidates on stdout, nothing on stderr, but still a failure: the query
    // did not resolve to one directory.
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let paths = stdout.lines().map(std::path::Path::new).collect::<Vec<_>>();
    assert!(
        paths
            .iter()
            .any(|path| common::canonical(path) == common::canonical(&root.join("proj/alpha")))
    );
    assert!(
        paths
            .iter()
            .any(|path| common::canonical(path) == common::canonical(&root.join("prod/alpha")))
    );
}

#[test]
fn json_mode_returns_structured_output() {
    let cwd = common::temp_dir("cli-json");
    let child = cwd.path().join("repo");
    fs::create_dir_all(&child).expect("create child");

    let output = common::dx()
        .arg("resolve")
        .arg("--json")
        .arg("repo")
        .current_dir(cwd.path())
        .output()
        .expect("run dx");

    assert!(output.status.success());
    let json = serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("parse json");
    assert_eq!(json["status"], "ok");
    common::assert_same_path(json["path"].as_str().expect("path string"), &child);
}

#[test]
fn resolve_uses_cwd_as_implicit_root_when_unset() {
    let cwd = common::temp_dir("cli-implicit-cwd-root");
    let target = cwd.path().join("workspace/project/src");
    fs::create_dir_all(&target).expect("create target");

    let output = common::dx()
        .arg("resolve")
        .arg("wo/pr/sr")
        .env_remove("DX_SEARCH_ROOTS")
        .current_dir(cwd.path())
        .output()
        .expect("run dx implicit cwd root");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    common::assert_same_path(String::from_utf8_lossy(&output.stdout).trim(), &target);
}

#[test]
fn resolves_delimiter_aware_segment_query() {
    let cwd = common::temp_dir("cli-delimiter-aware");
    let root = cwd.path().join("root");
    let target = root.join("cd-extras");
    fs::create_dir_all(&target).expect("create target");

    let output = common::dx()
        .arg("resolve")
        .arg("cd-e")
        .env("DX_SEARCH_ROOTS", root.display().to_string())
        .current_dir(cwd.path())
        .output()
        .expect("run dx delimiter-aware resolve");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    common::assert_same_path(String::from_utf8_lossy(&output.stdout).trim(), &target);
}

#[test]
fn resolves_doubled_period_segment_query() {
    let cwd = common::temp_dir("cli-gap-aware");
    let root = cwd.path().join("root");
    let target = root.join("PowerShell");
    fs::create_dir_all(&target).expect("create target");

    let output = common::dx()
        .arg("resolve")
        .arg("p..shell")
        .env("DX_SEARCH_ROOTS", root.display().to_string())
        .env("DX_CASE_SENSITIVE", "false")
        .current_dir(cwd.path())
        .output()
        .expect("run dx gap-aware resolve");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    common::assert_same_path(String::from_utf8_lossy(&output.stdout).trim(), &target);
}

/// The whole exit-code rule in one place: `dx resolve` exits 0 if and only if
/// the query resolved to exactly one directory. `--list` and `--json` choose how
/// the outcome is presented; they never change whether it succeeded.
///
/// The stream split is contract too, because it is the only way to tell
/// ambiguity from a hard failure without parsing: ambiguity writes stdout and
/// leaves stderr empty, a hard failure does the reverse.
#[test]
fn resolve_exit_code_is_one_directory_or_failure() {
    let cwd = common::temp_dir("cli-exit-code-matrix");
    let root = cwd.path().join("root");
    fs::create_dir_all(root.join("solo")).expect("create solo");
    fs::create_dir_all(root.join("proj/alpha")).expect("create proj alpha");
    fs::create_dir_all(root.join("prod/alpha")).expect("create prod alpha");

    /// Expectations are stated for plain mode; the loop below adjusts them for
    /// the modes that can report the outcome on stdout instead.
    struct Case {
        query: &'static str,
        outcome: &'static str,
        code: i32,
        stdout_empty: bool,
        stderr_empty: bool,
    }

    let cases = [
        Case {
            query: "solo",
            outcome: "resolved",
            code: 0,
            stdout_empty: false,
            stderr_empty: true,
        },
        Case {
            query: "pro/al",
            outcome: "ambiguous",
            code: 1,
            stdout_empty: true,
            stderr_empty: false,
        },
        Case {
            query: "nothing-matches-this",
            outcome: "not found",
            code: 1,
            stdout_empty: true,
            stderr_empty: false,
        },
    ];

    for case in cases {
        for flags in [vec![], vec!["--list"], vec!["--json"]] {
            let mode = flags.first().copied().unwrap_or("plain");
            let output = common::dx()
                .arg("resolve")
                .args(&flags)
                .arg(case.query)
                .env("DX_SEARCH_ROOTS", root.display().to_string())
                .current_dir(cwd.path())
                .output()
                .expect("run dx");

            // The case table describes plain mode. A machine-readable mode moves
            // the outcome to stdout only where it has a representation there:
            // both modes can list candidates, but only `--json` can say
            // "not_found" — plain `--list` has nothing to list on a miss.
            let reported_on_stdout = (case.outcome == "ambiguous" && mode != "plain")
                || (case.outcome == "not found" && mode == "--json");
            let stdout_empty = !reported_on_stdout && case.stdout_empty;
            let stderr_empty = reported_on_stdout || case.stderr_empty;

            assert_eq!(
                output.status.code(),
                Some(case.code),
                "{} query in {mode} mode should exit {}",
                case.outcome,
                case.code
            );
            assert_eq!(
                output.stdout.is_empty(),
                stdout_empty,
                "{} query in {mode} mode: unexpected stdout {:?}",
                case.outcome,
                String::from_utf8_lossy(&output.stdout)
            );
            assert_eq!(
                output.stderr.is_empty(),
                stderr_empty,
                "{} query in {mode} mode: unexpected stderr {:?}",
                case.outcome,
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

#[test]
fn json_not_found_writes_json_and_no_stderr() {
    let cwd = common::temp_dir("cli-json-not-found");

    let output = common::dx()
        .args(["resolve", "--json", "nothing-matches-this"])
        .env("DX_SEARCH_ROOTS", cwd.path().display().to_string())
        .current_dir(cwd.path())
        .output()
        .expect("run dx");

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let json = serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("parse json");
    assert_eq!(json["status"], "error");
    assert_eq!(json["reason"], "not_found");
    assert!(json["path"].is_null());
    assert!(json["candidates"].is_null());
}
