mod common;

use dx::internal::{AppConfig, ConfigError, config_path};
use std::{env, path::PathBuf};

#[test]
fn config_file_and_environment_precedence() {
    let temp = common::temp_dir("config");
    let file = temp.path().join("dx.toml");
    for case in ["file", "overrides", "missing", "empty"] {
        let mut child = common::command(env::current_exe().unwrap());
        child
            .current_dir(temp.path())
            .args(["--ignored", "--exact", "config_child", "--nocapture"])
            .env("DX_TEST_CONFIG_DIR", common::canonical(temp.path()))
            .env("DX_TEST_CONFIG_CASE", case)
            .env("DX_CONFIG", &file);
        match case {
            "file" => std::fs::write(
                &file,
                "search_roots=['/tmp/r1']\n[resolve]\ncase_sensitive=false\n",
            )
            .unwrap(),
            "overrides" => {
                std::fs::write(&file, "search_roots=['/tmp/r1']\n[resolve]\ncase_sensitive=true\n[menu]\nmax_rows=8\n").unwrap();
                child
                    .env("DX_SEARCH_ROOTS", env::join_paths(["r2", "r3"]).unwrap())
                    .env("DX_CASE_SENSITIVE", "false")
                    .env("DX_MENU_MAX_ROWS", "5");
            }
            "missing" => {
                child.env("DX_CONFIG", temp.path().join("missing.toml"));
            }
            "empty" => {
                child.env("DX_CONFIG", "");
            }
            _ => unreachable!(),
        }
        let output = child.output().unwrap();
        assert!(
            output.status.success()
                && String::from_utf8_lossy(&output.stdout)
                    .contains(&format!("config checked: {case}")),
            "{case}: {output:?}"
        );
    }
}

#[test]
#[ignore = "run by config_file_and_environment_precedence"]
fn config_child() {
    let (Some(dir), Ok(case)) = (
        env::var_os("DX_TEST_CONFIG_DIR"),
        env::var("DX_TEST_CONFIG_CASE"),
    ) else {
        return;
    };
    if std::fs::canonicalize(".").ok() != Some(PathBuf::from(dir)) {
        return;
    }
    match case.as_str() {
        "file" => {
            let loaded = AppConfig::load().unwrap();
            assert_eq!(loaded.search_roots, vec![PathBuf::from("/tmp/r1")]);
            assert!(!loaded.resolve.case_sensitive);
        }
        "overrides" => {
            let loaded = AppConfig::load().unwrap();
            assert_eq!(
                loaded.search_roots,
                [PathBuf::from("r2"), PathBuf::from("r3")]
            );
            assert!(!loaded.resolve.case_sensitive);
            assert_eq!(loaded.menu.max_rows, 5);
        }
        "missing" => assert!(matches!(
            AppConfig::load(),
            Err(ConfigError::MissingExplicit(_))
        )),
        "empty" => assert_eq!(
            config_path(),
            dirs::config_dir().map(|dir| dir.join("dx/config.toml"))
        ),
        _ => unreachable!(),
    }
    println!("config checked: {case}");
}
