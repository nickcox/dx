use super::{common, support::pwsh_available};

fn history_case(script: &str) {
    if !pwsh_available() {
        return;
    }
    let temp = common::path_temp_dir("pwsh-history");
    let setup = r#"
Invoke-Expression (dx init pwsh --command-not-found | Out-String)
$root = $PWD.Path
$a = Join-Path $root 'ordinary'
$b = Join-Path $root 'release[2]'
$other = Join-Path $root 'release2'
foreach ($dir in $a,$b,$other) { [void][IO.Directory]::CreateDirectory($dir) }
$file = Join-Path $env:XDG_RUNTIME_DIR 'dx-sessions/history.json'
function bytes { [Convert]::ToBase64String([IO.File]::ReadAllBytes($file)) }
function simulate_removed_target {
    & (Get-Module dx) {
        $script:lookup = ${function:__dx_current_path}
        function script:__dx_current_path($CommandArgs) {
            $missing = Join-Path $PWD.Path 'missing'
            [void][IO.Directory]::CreateDirectory($missing)
            $result = & $script:lookup -CommandArgs @('resolve','--',$missing)
            [IO.Directory]::Delete($missing)
            return $result
        }
    }
}
function check($here, $undo, $redo) {
    $state = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
    if ($PWD.Path -cne $here -or $state.cwd -cne $here -or
        ($state.undo -join '|') -cne ($undo -join '|') -or
        ($state.redo -join '|') -cne ($redo -join '|')) {
        throw "Expected $here, undo=$undo redo=$redo; actual $PWD $(ConvertTo-Json $state -Compress)"
    }
}
Microsoft.PowerShell.Management\Set-Location -LiteralPath $a
dx stack push $a | Out-Null
cd -LiteralPath $b
check $b @($a) @()
"#;
    let output = common::command("pwsh")
        .current_dir(temp.path())
        .env("DX_FRECENCY", "1")
        .env("DX_SESSION", "history")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("{setup}\n{script}\n'completed'"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("9999"), "leaked diagnostic: {stderr}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "completed");
}

#[cfg(unix)]
#[test]
fn unsafe_destinations_never_select_siblings_or_change_history() {
    history_case(
        r##"
$env:PATH = "${root}:$env:PATH"
$provider = Join-Path $root 'zoxide'
[IO.File]::WriteAllText($provider, "#!/bin/sh`nprintf '%s\n' `"`$DX_TEST_PATH`"`n")
chmod +x $provider
foreach ($suffix in "`nx","`n","`rx") {
    $bad = Join-Path $root "report$suffix"
    $short = Join-Path $root 'report'
    $joined = Join-Path $root 'report x'
    $child = Join-Path $bad 'child'
    foreach ($dir in $short,$joined,$child) { [void][IO.Directory]::CreateDirectory($dir) }
    $env:DX_TEST_PATH = $bad
    $state = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
    $state.undo = @($short,$joined,$bad)
    $state.redo = @($short,$joined,$bad)
    [IO.File]::WriteAllText($file, (ConvertTo-Json $state))
    $before = bytes
    foreach ($action in { back },{ back 1 },{ forward },{ forward 1 },{ cdr },{ cdf }) {
        & $action
        if ($PWD.Path -cne $b -or (bytes) -cne $before) { throw "Changed state: $action -> $PWD" }
    }
    cd $bad -ErrorAction SilentlyContinue
    if ($? -or $LASTEXITCODE -ne 3 -or $PWD.Path -cne $b -or (bytes) -cne $before) { throw 'unsafe cd' }
    try { & $bad } catch [System.Management.Automation.CommandNotFoundException] {}
    if ($PWD.Path -cne $b -or (bytes) -cne $before) { throw 'unsafe auto-cd' }
    Microsoft.PowerShell.Management\Set-Location -LiteralPath $child
    up
    if ($PWD.Path -cne $child -or (bytes) -cne $before) { throw 'unsafe up' }
    Microsoft.PowerShell.Management\Set-Location -LiteralPath $b
    $bad | cd
    if ($PWD.Path -cne $bad -or (bytes) -cne $before) { throw 'unsafe native visit' }
    cd -LiteralPath $b
    if ($PWD.Path -cne $b -or (bytes) -cne $before) { throw 'unsafe native origin' }
}
"##,
    );
}

#[cfg(unix)]
#[test]
fn checked_jumps_preserve_unicode_and_trailing_spaces() {
    history_case(
        r##"
$env:PATH = "${root}:$env:PATH"
$provider = Join-Path $root 'zoxide'
[IO.File]::WriteAllText($provider, "#!/bin/sh`nprintf '%s\n' `"`$DX_TEST_PATH`"`n")
chmod +x $provider
$env:DX_TEST_PATH = $dest = Join-Path $root 'test ü  '
foreach ($dir in $dest,$dest.TrimEnd()) { [void][IO.Directory]::CreateDirectory($dir) }
z
check $dest @($a,$b) @()
back
check $b @($a) @($dest)
forward 1
check $dest @($a,$b) @()
cd -LiteralPath $b
cdr
check $dest @($a,$b,$dest,$b) @()
"##,
    );
}

#[cfg(unix)]
#[test]
fn checked_paths_ignore_console_encoding() {
    history_case(
        r##"
$env:PATH = "${root}:$env:PATH"
$provider = Join-Path $root 'zoxide'
[IO.File]::WriteAllText($provider, "#!/bin/sh`nprintf '%s\n' `"`$DX_TEST_PATH`"`n")
chmod +x $provider
$env:DX_TEST_PATH = $dest = Join-Path $root 'café  '
$wrong = [Text.Encoding]::Latin1.GetString([Text.Encoding]::UTF8.GetBytes($dest))
$child = Join-Path $dest 'child'
foreach ($dir in $wrong,$child) { [void][IO.Directory]::CreateDirectory($dir) }
[Console]::OutputEncoding = [Text.Encoding]::Latin1
foreach ($action in { cd $dest },{ & $dest },{ cdr },{ z }) {
    Microsoft.PowerShell.Management\Set-Location -LiteralPath $a
    $state = @{cwd=$a; undo=@($dest); redo=@()}
    [IO.File]::WriteAllText($file, (ConvertTo-Json $state))
    & $action
    check $dest @($dest,$a) @()
}
Microsoft.PowerShell.Management\Set-Location -LiteralPath $child
up
check $dest @($dest,$a,$dest,$child) @()
"##,
    );
}

#[test]
fn literal_stop_parsing_token_is_a_selector() {
    history_case(
        r#"
$dest = Join-Path $root '--%'
[void][IO.Directory]::CreateDirectory($dest)
cd -LiteralPath $dest
cd -LiteralPath $a
cd -LiteralPath $b
$before = bytes
up '--%'
if ($PWD.Path -cne $b -or (bytes) -cne $before) { throw 'up ignored selector' }
cdr '--%'
check $dest @($a,$b,$dest,$a,$b) @()
"#,
    );
}

#[cfg(unix)]
#[test]
fn unix_backslash_is_not_a_separator_in_checked_paths() {
    history_case(
        r#"
$dest = "$root/slash\d"
$wrong = "$root/slash/d"
foreach ($dir in $dest,$wrong) { [void][IO.Directory]::CreateDirectory($dir) }
$state = @{cwd=$b; undo=@($wrong,$dest); redo=@($dest)}
[IO.File]::WriteAllText($file, (ConvertTo-Json $state))
$before = bytes
foreach ($action in { back },{ forward 1 },{ cdr },{ cd $dest -ErrorAction SilentlyContinue }) {
    & $action
    if ($PWD.Path -cne $b -or (bytes) -cne $before) { throw "Reinterpreted path: $action -> $PWD" }
}
"#,
    );
}

#[test]
fn up_diagnostics_follow_powershell_redirection() {
    history_case(
        r#"
$before = bytes
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$message = @(up 9999 2>&1)
if ($LASTEXITCODE -ne 1 -or $message.Count -ne 1 -or
    $message[0] -isnot [System.Management.Automation.ErrorRecord] -or
    $message[0].ToString() -notmatch '9999') { throw "unexpected diagnostic: $message" }
up 9999 2>$null
if ($LASTEXITCODE -ne 1 -or $PWD.Path -cne $b -or (bytes) -cne $before) { throw 'suppressed up' }
"#,
    );
}

#[cfg(unix)]
#[test]
fn jump_failures_honour_native_stop_preference() {
    history_case(
        r##"
if (-not (Get-Variable PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue)) { return }
$env:PATH = "${root}:$env:PATH"
$provider = Join-Path $root 'zoxide'
[IO.File]::WriteAllText($provider, "#!/bin/sh`nexit 1`n")
chmod +x $provider
$before = bytes
$PSNativeCommandUseErrorActionPreference = $true
$ErrorActionPreference = 'Stop'
foreach ($action in { up 9999 },{ cdr 'missing-target' },{ z 'missing-target' }) {
    try {
        & $action 2>$null
        throw "expected native failure for $action"
    } catch {
        if ($_.Exception.GetType().Name -ne 'NativeCommandExitException' -or
            $_.Exception.ExitCode -ne 1 -or $LASTEXITCODE -ne 1) { throw }
    }
    if ($PWD.Path -cne $b -or (bytes) -cne $before) { throw "changed state: $action" }
}
"##,
    );
}

#[test]
fn literal_history_and_native_wildcards() {
    history_case(
        r#"
back
check $a @() @($b)
forward
check $b @($a) @()
cd -Path $b
check $other @($a,$b) @()
back
check $b @($a) @($other)
"#,
    );
}

#[test]
fn resolved_cd_uses_literal_parent() {
    history_case(
        r#"
$child = Join-Path $b 'child'
[void][IO.Directory]::CreateDirectory($child)
cd -LiteralPath $child
if ((dx resolve ..) -ne $b) { throw 'expected dx to resolve the parent' }
cd ..
check $b @($a,$b,$child) @()
"#,
    );
}

#[cfg(unix)]
#[test]
fn inaccessible_history_target_leaves_state_unchanged() {
    history_case(
        r#"
if ((id -u) -eq '0') { return }
$child = Join-Path $a 'hidden'
[void][IO.Directory]::CreateDirectory($child)
cd -LiteralPath $child
cd -LiteralPath $b
$before = bytes
chmod 000 $a
try {
    back
    if ($?) { throw 'inaccessible back succeeded' }
} finally {
    chmod 700 $a
}
check $b @($a,$b,$child) @()
if ((bytes) -cne $before) { throw 'back changed session' }
"#,
    );
}

#[test]
fn missing_history_targets_leave_state_unchanged() {
    history_case(
        r#"
[IO.Directory]::Delete($a)
$before = bytes
back
if ($? -or $Error[0].CategoryInfo.Category -ne 'ObjectNotFound') { throw 'expected back error' }
check $b @($a) @()
if ((bytes) -cne $before) { throw 'back changed session' }
[void][IO.Directory]::CreateDirectory($a)
back
[IO.Directory]::Delete($b)
$before = bytes
$ErrorActionPreference = 'SilentlyContinue'
$message = forward 2>&1
if ($? -or $message) { throw 'expected silent forward failure' }
try {
    forward -ErrorAction Stop
    throw 'expected terminating forward error'
} catch [System.Management.Automation.ItemNotFoundException] {}
check $a @() @($b)
if ((bytes) -cne $before) { throw 'forward changed session' }
"#,
    );
}

#[test]
fn successful_up_records_untracked_origin() {
    history_case(
        r#"
Microsoft.PowerShell.Management\Set-Location -LiteralPath $other
up
if (-not $?) { throw 'up failed' }
check $root @($a,$b,$other) @()
"#,
    );
}

#[test]
fn failed_jumps_do_not_record_untracked_origin() {
    history_case(
        r#"
Microsoft.PowerShell.Management\Set-Location -LiteralPath $other
$before = bytes
simulate_removed_target
foreach ($jump in 'up','cdr','cdf') {
    & $jump
    if ($? -or $Error[0].CategoryInfo.Category -ne 'ObjectNotFound') { throw "expected $jump error" }
    if ($PWD.Path -cne $other -or (bytes) -cne $before) { throw "$jump changed location or history" }
}
"#,
    );
}

#[test]
fn recent_jump_skips_provider_origin() {
    history_case(
        r#"
Microsoft.PowerShell.Management\Set-Location Env:
cdr ordinary
check $a @($a,$b) @()
"#,
    );
}

#[cfg(target_os = "linux")]
#[test]
fn case_only_changes_are_visits() {
    history_case(
        r#"
$upper = Join-Path $root 'Ordinary'
if ([IO.Directory]::Exists($upper)) { return }
[void][IO.Directory]::CreateDirectory($upper)
cd -LiteralPath $a
cd -LiteralPath $upper
check $upper @($a,$b,$a) @()
cdr
check $a @($a,$b,$a,$upper) @()
"#,
    );
}

#[test]
fn auto_cd_records_origin_and_reports_failed_navigation() {
    history_case(
        r#"
Microsoft.PowerShell.Management\Set-Location -LiteralPath $root
./ordinary
check $a @($a,$b,$root) @()
$before = bytes
simulate_removed_target
$Error.Clear()
try { ./gone } catch [System.Management.Automation.CommandNotFoundException] {}
if (-not ($Error | Where-Object { $_.Exception -is [System.Management.Automation.ItemNotFoundException] })) {
    throw 'expected location error'
}
if ($PWD.Path -cne $a -or (bytes) -cne $before) { throw 'failed auto-cd changed state' }
"#,
    );
}

#[test]
fn failed_apply_restores_literal_origin() {
    history_case(
        r#"
$before = bytes
& (Get-Module dx) {
    $script:invoke = ${function:__dx_stack_invoke}
    function script:__dx_stack_invoke($CommandArgs) {
        if ($CommandArgs -contains '--target') {
            $global:atApply = $PWD.Path
            $CommandArgs += '--invalid-option'
        }
        & $script:invoke -CommandArgs $CommandArgs
    }
}
back
if ($global:atApply -ne $a) { throw 'did not apply from destination' }
check $b @($a) @()
if ((bytes) -cne $before) { throw 'failed apply changed session' }
"#,
    );
}
