
if ($ExecutionContext.InvokeCommand.PSObject.Properties.Name -contains 'CommandNotFoundAction') {
    $script:__dx_command_not_found_handler = [System.EventHandler[System.Management.Automation.CommandLookupEventArgs]]{
        param($dxSender, $dxEventArgs)

        $cmd = $dxEventArgs.CommandName
        if ($env:DX_RESOLVE_GUARD) { return }
        if (-not (__dx_is_path_like $cmd)) { return }
        if (-not (Get-Command dx -ErrorAction SilentlyContinue)) { return }

        $env:DX_RESOLVE_GUARD = '1'
        try {
            $resolved = (dx --hook-path resolve -- $cmd 2>$null)
            $resolveStatus = $LASTEXITCODE
        } finally {
            Remove-Item Env:DX_RESOLVE_GUARD -ErrorAction SilentlyContinue
        }

        if ($resolveStatus -ne 0 -or -not $resolved) { return }

        if (__dx_visit $resolved) {
            $dxEventArgs.StopSearch = $true
            $dxEventArgs.CommandScriptBlock = { }
        }
    }

    $ExecutionContext.InvokeCommand.CommandNotFoundAction = $script:__dx_command_not_found_handler
    $script:__dx_installed_command_not_found_action = $true
}
