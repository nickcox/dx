use super::{common, support::pwsh_available};

fn history_case(script: &str) {
    if !pwsh_available() {
        return;
    }
    let temp = common::temp_dir("pwsh-history");
    let setup = r#"
Invoke-Expression (dx init pwsh --command-not-found | Out-String)
$root = $PWD.Path
$a = Join-Path $root 'ordinary'
$b = Join-Path $root 'release[2]'
$other = Join-Path $root 'release2'
foreach ($dir in $a,$b,$other) { [void][IO.Directory]::CreateDirectory($dir) }
$file = Join-Path $env:XDG_RUNTIME_DIR 'dx-sessions/history.json'
function bytes { [Convert]::ToBase64String([IO.File]::ReadAllBytes($file)) }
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
& (Get-Module dx) {
    function script:dx { $global:LASTEXITCODE = 0; Join-Path $PWD.Path 'missing' }
}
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
& (Get-Module dx) {
    function script:dx { $global:LASTEXITCODE = 0; Join-Path $PWD.Path 'missing' }
}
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
