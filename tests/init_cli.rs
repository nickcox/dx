mod common;

#[test]
fn frecency_wrappers_follow_path_and_override() {
    let temp = common::temp_dir("frecency");
    let check = |setting: Option<&str>, expected: bool| {
        let mut child = common::dx();
        child
            .current_dir(temp.path())
            .env("PATH", ".")
            .env_remove("DX_FRECENCY");
        if let Some(value) = setting {
            child.env("DX_FRECENCY", value);
        }
        let output = child.args(["init", "bash"]).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let script = String::from_utf8(output.stdout).unwrap();
        for wrapper in ["cdf() {", "z() {"] {
            assert_eq!(
                script.lines().any(|line| line == wrapper),
                expected,
                "{wrapper} with {setting:?}"
            );
        }
    };
    check(None, false);
    check(Some("1"), true);
    check(Some("banana"), false);
    let binary = temp.path().join(if cfg!(windows) {
        "zoxide.exe"
    } else {
        "zoxide"
    });
    std::fs::write(&binary, b"fixture").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o644)).unwrap();
        check(None, false);
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    check(None, true);
    check(Some("0"), false);
    check(Some("banana"), true);
}

#[test]
fn init_bash_prints_non_empty_output() {
    let output = common::dx()
        .args(["init", "bash"])
        .output()
        .expect("run init bash");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.trim().is_empty());
    assert!(stdout.contains("complete -F _dx -o bashdefault -o default dx"));
    assert!(stdout.contains("up()"));
    assert!(stdout.contains("back()"));
    assert!(stdout.contains("forward()"));
}

#[test]
fn init_zsh_prints_non_empty_output() {
    let output = common::dx()
        .args(["init", "zsh"])
        .output()
        .expect("run init zsh");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.trim().is_empty());
    assert!(stdout.contains("#compdef dx"));
    assert!(stdout.contains("compdef _dx_complete_ancestors up"));
    assert!(stdout.contains("up()"));
    assert!(stdout.contains("back()"));
    assert!(stdout.contains("forward()"));
}

#[test]
fn init_fish_prints_non_empty_output() {
    let output = common::dx()
        .args(["init", "fish"])
        .output()
        .expect("run init fish");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.trim().is_empty());
    assert!(stdout.contains("complete -c dx"));
    assert!(stdout.contains("function up"));
    assert!(stdout.contains("function back"));
    assert!(stdout.contains("function forward"));
}

#[test]
fn init_pwsh_prints_non_empty_output() {
    let output = common::dx()
        .args(["init", "pwsh"])
        .output()
        .expect("run init pwsh");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.trim().is_empty());
    assert!(stdout.contains("Register-ArgumentCompleter -Native -CommandName 'dx'"));
    assert!(stdout.contains("function Step-Up"));
    assert!(stdout.contains("function Undo-Location"));
    assert!(stdout.contains("function Redo-Location"));
    assert!(stdout.contains("__dx_set_alias up Step-Up"));
    assert!(stdout.contains("__dx_set_alias back Undo-Location"));
    assert!(stdout.contains("__dx_set_alias forward Redo-Location"));
}

#[test]
fn pwsh_completes_partial_dx_subcommands() {
    if !common::tool_available("pwsh") {
        return;
    }

    let script = "Invoke-Expression ((dx init pwsh | Out-String)); (TabExpansion2 -inputScript 'dx r' -cursorColumn 4).CompletionMatches | ForEach-Object { $_.CompletionText }";
    let output = common::command("pwsh")
        .args(["-NoProfile", "-Command", script])
        .output()
        .expect("run PowerShell completion");

    assert!(output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|value| value == "resolve")
    );
}

#[test]
fn init_unknown_shell_fails_with_diagnostic() {
    let output = common::dx()
        .args(["init", "unknown"])
        .output()
        .expect("run init unknown");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("invalid value"));
    assert!(stderr.contains("bash, zsh, fish, pwsh"));
}

#[test]
fn init_native_menu_is_power_shell_only() {
    let output = common::dx()
        .args(["init", "bash", "--native-menu"])
        .output()
        .expect("run init bash --native-menu");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("--native-menu is only supported for pwsh")
    );
}

#[test]
fn init_rejects_tui_and_native_menu_together() {
    let output = common::dx()
        .args(["init", "pwsh", "--menu", "--native-menu"])
        .output()
        .expect("run conflicting menu modes");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("cannot be used with"));
}

#[test]
fn init_bash_warns_and_ignores_command_not_found() {
    let output = common::dx()
        .args(["init", "bash", "--command-not-found"])
        .output()
        .expect("run init bash with command-not-found");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("command_not_found_handle"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("warning") && stderr.contains("--command-not-found"));
}

#[test]
fn init_bash_without_command_not_found_flag_excludes_handler() {
    let output = common::dx()
        .args(["init", "bash"])
        .output()
        .expect("run init bash");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("command_not_found_handle"));
}

#[test]
fn init_zsh_warns_and_ignores_command_not_found() {
    let output = common::dx()
        .args(["init", "zsh", "--command-not-found"])
        .output()
        .expect("run init zsh with command-not-found");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("command_not_found_handler"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("warning: ignoring --command-not-found because Zsh"));
    let plain = common::dx().args(["init", "zsh"]).output().unwrap();
    assert!(plain.status.success());
    assert!(plain.stderr.is_empty());
    assert_eq!(output.stdout, plain.stdout);
}

/// `dx init` with a setting in the config file, and the environment cleared so
/// only the file can supply it.
fn init_with_config(body: &str, args: &[&str], env: &[(&str, &str)]) -> std::process::Output {
    let temp = common::temp_dir("init-config");
    let file = temp.path().join("dx.toml");
    std::fs::write(&file, body).expect("write config file");

    let mut command = common::dx();
    command
        .args(["init"])
        .args(args)
        .env_remove("PATH")
        .env("DX_CONFIG", &file);
    for name in ["DX_MENU_COMMAND_MAPPINGS", "DX_PWSH_MENU_KEY"] {
        command.env_remove(name);
    }
    for (name, value) in env {
        command.env(name, value);
    }
    command.output().expect("run dx init")
}

#[test]
fn config_file_settings_produce_the_same_script_as_the_environment() {
    let from_file = init_with_config(
        "[menu]\ncommand_mappings = \"ls=path,cat=file\"\npwsh_key = \"F12\"\n",
        &["pwsh", "--menu"],
        &[],
    );

    let from_env = common::dx()
        .args(["init", "pwsh", "--menu"])
        .env_remove("PATH")
        .env("DX_MENU_COMMAND_MAPPINGS", "ls=path,cat=file")
        .env("DX_PWSH_MENU_KEY", "F12")
        .output()
        .expect("run dx init");

    assert!(from_file.status.success());
    assert!(from_env.status.success());
    assert_eq!(from_file.stdout, from_env.stdout);
}

#[test]
fn native_menu_can_disable_label_truncation_in_the_config_file() {
    let output = init_with_config(
        "[menu]\nitem_max_len = 0\nmax_results = 37\n",
        &["pwsh", "--native-menu"],
        &[("DX_MENU_ITEM_MAX_LEN", "12"), ("DX_MAX_MENU_RESULTS", "4")],
    );
    assert!(output.status.success());
    let script = String::from_utf8(output.stdout).unwrap();
    assert!(script.contains("$default = $null"));
    assert!(script.contains("$limit = 37L"));
}

#[test]
fn the_environment_overrides_config_file_settings() {
    let output = init_with_config(
        "[menu]\npwsh_key = \"F12\"\n",
        &["pwsh", "--menu"],
        &[("DX_PWSH_MENU_KEY", "F5")],
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Set-PSReadLineKeyHandler -Key 'F5'"));
    assert!(!stdout.contains("Set-PSReadLineKeyHandler -Key 'F12'"));
}

#[test]
fn a_broken_config_file_still_emits_a_usable_hook() {
    // The output is evaluated by shell profiles, so failing here would break
    // shell startup — much worse than ignoring the file.
    let output = init_with_config("{this is not toml\n", &["bash", "--menu"], &[]);

    assert!(
        output.status.success(),
        "init must not fail on a bad config"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("cd()"),
        "a real hook should still be emitted"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warning: ignoring config file"),
        "the problem should still be reported; stderr: {stderr}"
    );
}

#[test]
fn invalid_mappings_in_the_config_file_warn_rather_than_fail() {
    let output = init_with_config(
        "[menu]\ncommand_mappings = \"ls=path,badentry\"\n",
        &["bash", "--menu"],
        &[],
    );

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warning: ignoring menu.command_mappings"),
        "stderr: {stderr}"
    );
}

#[test]
fn init_ignores_invalid_menu_mappings_when_menu_disabled() {
    let output = common::dx()
        .args(["init", "bash"])
        .env_remove("PATH")
        .env("DX_MENU_COMMAND_MAPPINGS", "ls=path,badentry")
        .output()
        .expect("run init bash");

    assert!(output.status.success());
    assert!(!output.stdout.is_empty());
}

#[test]
fn invalid_mappings_in_the_environment_still_fail() {
    // A value the user just typed is worth failing on; a stale config file is not.
    let output = init_with_config(
        "",
        &["bash", "--menu"],
        &[("DX_MENU_COMMAND_MAPPINGS", "ls=path,badentry")],
    );

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("invalid DX_MENU_COMMAND_MAPPINGS"),
        "stderr: {stderr}"
    );
}
