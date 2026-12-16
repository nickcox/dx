if (-not $env:DX_SESSION) {
    $env:DX_SESSION = [string]$PID
}

Get-Module -Name dx | Remove-Module -ErrorAction SilentlyContinue

$__dx_previous_aliases = @{}
foreach ($__dx_alias_name in @(__DX_PWSH_MANAGED_ALIASES__)) {
    $__dx_alias = Get-Alias -Name $__dx_alias_name -ErrorAction SilentlyContinue
    if ($__dx_alias) {
        $__dx_previous_aliases[$__dx_alias_name] = [PSCustomObject]@{
            Definition = $__dx_alias.Definition
            Options = $__dx_alias.Options
        }
    } else {
        $__dx_previous_aliases[$__dx_alias_name] = $null
    }
}

$Global:__dx_previous_aliases_for_cleanup = $__dx_previous_aliases
function global:__dx_restore_aliases {
    foreach ($__dx_alias_name in @(__DX_PWSH_MANAGED_ALIASES__)) {
        $__dx_previous = $Global:__dx_previous_aliases_for_cleanup[$__dx_alias_name]
        if ($null -ne $__dx_previous) {
            Set-Alias -Name $__dx_alias_name -Value $__dx_previous.Definition -Scope Global -Option $__dx_previous.Options -Force
        } else {
            Remove-Item -LiteralPath "Alias:\$__dx_alias_name" -Force -ErrorAction SilentlyContinue
        }
    }
    Remove-Variable -Name __dx_previous_aliases_for_cleanup -Scope Global -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath Function:global:__dx_restore_aliases -Force -ErrorAction SilentlyContinue
}

New-Module -Name dx -ScriptBlock {

$script:__dx_has_command_not_found_action = $ExecutionContext.InvokeCommand.PSObject.Properties.Name -contains 'CommandNotFoundAction'
$script:__dx_previous_command_not_found_action = $null
$script:__dx_installed_command_not_found_action = $false
if ($script:__dx_has_command_not_found_action) {
    $script:__dx_previous_command_not_found_action = $ExecutionContext.InvokeCommand.CommandNotFoundAction
}
$script:__dx_installed_menu_key = $null

function __dx_is_path_like {
    param([string]$Cmd)
    return $Cmd -match '(/|^\.|^~|^\.{3,}$|-|_|\.\.)'
}

function __dx_push_path {
    param([string]$Path)

    if ($Path) {
        __dx_stack_invoke -CommandArgs @('stack', 'push', '--', $Path) *> $null
    }
}

function __dx_stack_invoke {
    param([string[]]$CommandArgs)

    # History must work even if the current directory is no longer accessible.
    $fallback = $HOME
    if (-not $fallback -and $env:USERPROFILE) {
        $fallback = $env:USERPROFILE
    }
    if (-not $fallback) {
        $fallback = [System.IO.Path]::GetTempPath()
    }
    if (-not $fallback) {
        return [PSCustomObject]@{ Output = @(); ExitCode = 1 }
    }

    __dx_invoke_path -CommandArgs $CommandArgs -WorkingDirectory $fallback
}

function __dx_current_path {
    param([string[]]$CommandArgs)

    $cwd = $ExecutionContext.SessionState.Path.CurrentFileSystemLocation.ProviderPath
    $result = __dx_invoke_path -CommandArgs $CommandArgs -WorkingDirectory $cwd
    $global:LASTEXITCODE = $result.ExitCode
    if ($CommandArgs[0] -ne 'resolve' -and $result.PSObject.Properties['Diagnostic']) {
        if ($CommandArgs[0] -eq 'navigate' -and $result.Diagnostic) {
            # Native stderr is redirectable but does not itself trigger Stop.
            Write-Error -Message $result.Diagnostic -ErrorId NativeCommandError -ErrorAction Continue
        }
        if ($result.ExitCode -ne 0 -and (Get-Variable PSNativeCommandUseErrorActionPreference -ValueOnly -ErrorAction Ignore)) {
            if ($CommandArgs[0] -eq 'complete') {
                __dx_native_failure $result 2>$null
            } else {
                __dx_native_failure $result
            }
        }
    }
    return $result.Output
}

function __dx_native_failure {
    param($Result)

    $message = "Program dx ended with non-zero exit code: $($Result.ExitCode)."
    $id = 'ProgramExitedWithNonZeroCode'
    # PowerShell exposes the exception type but not a public constructor.
    $exception = $null
    try {
        $type = 'System.Management.Automation.NativeCommandExitException' -as [type]
        if ($type) {
            $ctor = $type.GetConstructor('Instance,NonPublic,Public', $null,
                [type[]]@([string],[int],[int],[string],[string]), $null)
            if ($ctor) {
                $exception = $ctor.Invoke(@($Result.Program, $Result.ExitCode, $Result.ProcessId, $message, $id))
            }
        }
    } catch {
        # Hosts can restrict access to non-public members.
        $exception = $null
    }
    if ($exception) { Write-Error -Exception $exception -ErrorId $id }
    else { Write-Error -Message $message -ErrorId $id }
}

function __dx_invoke_path {
    param([string[]]$CommandArgs, [string]$WorkingDirectory)

    $dxCommand = Get-Command dx -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $dxCommand) {
        return [PSCustomObject]@{ Output = $null; ExitCode = 127 }
    }

    $startInfo = [System.Diagnostics.ProcessStartInfo]::new()
    $startInfo.FileName = $dxCommand.Source
    $startInfo.WorkingDirectory = $WorkingDirectory
    $startInfo.UseShellExecute = $false
    $startInfo.RedirectStandardOutput = $true
    $startInfo.RedirectStandardError = $true
    $startInfo.StandardErrorEncoding = [Text.Encoding]::UTF8
    $startInfo.StandardOutputEncoding = [Text.Encoding]::UTF8
    [void]$startInfo.ArgumentList.Add('--hook-path')
    foreach ($argument in $CommandArgs) {
        [void]$startInfo.ArgumentList.Add($argument)
    }

    $process = $null
    try {
        $process = [System.Diagnostics.Process]::Start($startInfo)
        $processId = $process.Id
        $errors = $process.StandardError.ReadToEndAsync()
        $outputText = $process.StandardOutput.ReadToEnd()
        $diagnostic = $errors.GetAwaiter().GetResult().TrimEnd([char[]]"`r`n")
        $process.WaitForExit()
        $status = $process.ExitCode
    } catch {
        return [PSCustomObject]@{ Output = $null; ExitCode = 1 }
    } finally {
        if ($null -ne $process) { $process.Dispose() }
    }

    $output = $null
    if ($status -eq 0 -and $outputText.EndsWith("`n")) {
        $output = $outputText.Substring(0, $outputText.Length - 1)
        if (__dx_unsafe_path $output) {
            return [PSCustomObject]@{ Output = $null; ExitCode = 3 }
        }
    }

    return [PSCustomObject]@{
        Output = $output; ExitCode = $status; Diagnostic = $diagnostic
        Program = $startInfo.FileName; ProcessId = $processId
    }
}

function __dx_jump_target {
    param([string]$Mode, [string]$Query)

    if (-not (Get-Command dx -ErrorAction SilentlyContinue)) { return }
    $dxArgs = @('complete', $Mode)
    if ($Query) { $dxArgs += @('--', $Query) }
    __dx_current_path -CommandArgs $dxArgs
}

function __dx_complete_mode {
    param(
        [string]$Mode,
        [string]$Word,
        [string[]]$ExtraArgs
    )

    if (-not (Get-Command dx -ErrorAction SilentlyContinue)) {
        return @()
    }

    $dxArgs = @("complete", $Mode)
    if ($ExtraArgs) {
        $dxArgs += $ExtraArgs
    }
    if ($Word) {
        $dxArgs += @($Word)
    }

    $output = (& dx @dxArgs 2>$null)
    if ($LASTEXITCODE -ne 0) {
        return @()
    }

    return @($output | Where-Object { $_ -and $_.Trim().Length -gt 0 })
}

function __dx_nav_wrapper {
    param(
        [System.Management.Automation.PSCmdlet]$Caller,
        [ValidateSet('up')]
        [string]$Mode,
        [string]$Selector
    )

    if (-not (Get-Command dx -ErrorAction SilentlyContinue)) {
        return
    }

    $dxArgs = @('navigate', $Mode)
    if ($Selector) { $dxArgs += @('--', $Selector) }
    $target = __dx_current_path -CommandArgs $dxArgs
    if (-not $target) {
        return
    }

    $null = __dx_visit $target $Caller
}

function __dx_stack_wrapper {
    param(
        [System.Management.Automation.PSCmdlet]$Caller,
        [ValidateSet('back', 'forward')]
        [string]$Mode,
        [string]$Selector
    )

    if (-not (Get-Command dx -ErrorAction SilentlyContinue)) {
        return
    }

    $origin = $PWD.Path

    $dest = $null
    if ($Selector) {
        $navigateResult = __dx_stack_invoke -CommandArgs @('navigate', $Mode, '--', $Selector)
        $target = $navigateResult.Output
        if ($navigateResult.ExitCode -ne 0 -or -not $target) {
            return
        }

        $previewResult = __dx_stack_invoke -CommandArgs @('stack', $Mode, '--preview', '--target', $target)
    } else {
        $previewResult = __dx_stack_invoke -CommandArgs @('stack', $Mode, '--preview')
    }
    $dest = $previewResult.Output

    if ($previewResult.ExitCode -ne 0 -or -not $dest) {
        return
    }

    if (-not (__dx_set_location_native $dest $Caller)) { return }
    $applyResult = __dx_stack_invoke -CommandArgs @('stack', $Mode, '--target', $dest)
    if ($applyResult.ExitCode -ne 0) {
        $null = __dx_set_location_native $origin $Caller
    }
}

function __dx_set_location_native {
    param([string]$Destination, [System.Management.Automation.PSCmdlet]$Caller)

    if (-not $Caller) {
        Microsoft.PowerShell.Management\Set-Location -LiteralPath $Destination
        return $?
    }

    # Report the native error through the public command so its status and error preference apply.
    Microsoft.PowerShell.Management\Set-Location -LiteralPath $Destination -ErrorAction SilentlyContinue -ErrorVariable locationError
    $success = $?
    if (-not $success) { $Caller.WriteError($locationError[0]) }
    return $success
}

function __dx_visit {
    param([string]$Destination, [System.Management.Automation.PSCmdlet]$Caller)

    $origin = Get-Location
    if (-not (__dx_set_location_native $Destination $Caller)) { return $false }
    __dx_record_visit $origin (Get-Location)
    return $true
}

function __dx_unsafe_path {
    param([string]$Path)

    # Even -LiteralPath treats a Unix filename's backslash as a separator.
    return $Path -match '[\r\n]' -or (-not $IsWindows -and $Path.Contains('\'))
}

function __dx_record_visit {
    param($Origin, $Destination)

    if (-not (__dx_is_filesystem_location $Destination)) { return }
    # Native binding can reach paths that dx cannot record. Check both before either push.
    if (__dx_unsafe_path $Destination.Path) { return }
    if (__dx_is_filesystem_location $Origin) {
        if (__dx_unsafe_path $Origin.Path) { return }
        if ($Destination.Path -ceq $Origin.Path -or ($IsWindows -and $Destination.Path -eq $Origin.Path)) { return }
        __dx_push_path $Origin.Path
    }
    __dx_push_path $Destination.Path
}

function __dx_is_filesystem_location {
    param([System.Management.Automation.PathInfo]$Location)
    return $Location -and $Location.Provider.Name -eq 'FileSystem'
}

function __dx_is_resolvable_path {
    param([string]$Path)

    if (-not $Path -or $Path -in @('-', '+')) {
        return $false
    }

    if ($Path -match '[*?\[\]]' -or $Path -match '^[^\\/:]+::' -or $Path -match '^[A-Za-z][A-Za-z0-9_-]+:') {
        return $false
    }

    return $true
}

function __dx_set_alias {
    param(
        [string]$Name,
        [string]$Value,
        [object]$Options
    )

    if ($PSBoundParameters.ContainsKey('Options')) {
        Set-Alias -Name $Name -Value $Value -Scope Global -Option $Options -Force
        return
    }

    $existing = Get-Alias -Name $Name -ErrorAction SilentlyContinue
    if ($existing) {
        Set-Alias -Name $Name -Value $Value -Scope Global -Option $existing.Options -Force
    } else {
        Set-Alias -Name $Name -Value $Value -Scope Global -Force
    }
}

function Set-DxLocation {
    <#
    .SYNOPSIS
        Changes location using dx to resolve abbreviated directory names.
    .DESCRIPTION
        From a file system location, cd tries dx resolve for a plain path. If dx
        finds no match, PowerShell tries the original path with Set-Location.
        If dx reports an unsafe path, the location stays unchanged.
        Wildcards, literal paths, provider paths such as Env: and pipeline input
        go directly to Set-Location.
        When you move between directories, dx records the move in this session.
    .PARAMETER Path
        The destination path. You can shorten directory names to prefixes if
        the whole abbreviated path has a unique match.
        Omit the path to go home. The values - and + use PowerShell's own history.
    .PARAMETER LiteralPath
        The exact path to use without expanding wildcards or abbreviations.
    .PARAMETER PassThru
        Changes location and also returns the new location. With -StackName,
        returns the selected stack instead.
    .PARAMETER StackName
        Makes the named PowerShell location stack the default in the dx module
        without changing location. Stacks created outside the module may not
        be visible here. This stack is separate from the dx session history.
    .EXAMPLE
        cd pr/dx

        If pr/dx does not exist, goes to projects/dx when it is the only match
        for pr/dx, even if other directory names also start with pr.
    .EXAMPLE
        Set-DxLocation -LiteralPath './release[2]' -PassThru

        Enters the directory named release[2] and returns its location.
    .INPUTS
        System.String. You can pipe a path to this command.
    .OUTPUTS
        System.Management.Automation.PathInfo. Returned with -PassThru for a location.
    .OUTPUTS
        System.Management.Automation.PathInfoStack. Returned with -StackName and -PassThru.
    .LINK
        Set-Location
    .LINK
        Step-Up
    .LINK
        Undo-Location
    #>
    [CmdletBinding(DefaultParameterSetName = 'Path')]
    param(
        [Parameter(ParameterSetName = 'Path', Position = 0, ValueFromPipeline, ValueFromPipelineByPropertyName)]
        [string]$Path,

        [Parameter(ParameterSetName = 'LiteralPath', Mandatory, ValueFromPipelineByPropertyName)]
        [Alias('PSPath', 'LP')]
        [string]$LiteralPath,

        [switch]$PassThru,

        [Parameter(ParameterSetName = 'Stack', ValueFromPipelineByPropertyName)]
        [string]$StackName
    )

    begin {
        $startLocation = Get-Location
        $nativeParameters = @{} + $PSBoundParameters
        $steppablePipeline = $null

        if (
            $PSCmdlet.ParameterSetName -eq 'Path' -and
            $PSBoundParameters.ContainsKey('Path') -and
            -not $MyInvocation.ExpectingInput -and
            (__dx_is_filesystem_location $startLocation) -and
            (__dx_is_resolvable_path $Path) -and
            (Get-Command dx -ErrorAction SilentlyContinue)
        ) {
            $resolved = __dx_current_path -CommandArgs @('resolve', '--', $Path)
            if ($LASTEXITCODE -eq 3) {
                $PSCmdlet.WriteError([System.Management.Automation.ErrorRecord]::new(
                    [ArgumentException]::new('dx cannot safely return this path.'),
                    'UnsafeHookPath', 'InvalidArgument', $Path))
                return
            }
            if ($resolved) {
                $nativeParameters.Remove('Path')
                $nativeParameters['LiteralPath'] = $resolved
            }
        }

        $nativeCommand = $ExecutionContext.InvokeCommand.GetCommand(
            'Microsoft.PowerShell.Management\Set-Location',
            [System.Management.Automation.CommandTypes]::Cmdlet
        )
        $scriptCommand = { & $nativeCommand @nativeParameters }
        $steppablePipeline = $scriptCommand.GetSteppablePipeline($MyInvocation.CommandOrigin)
        $steppablePipeline.Begin($PSCmdlet)
    }

    process {
        if ($steppablePipeline) { $steppablePipeline.Process($_) }
    }

    end {
        if (-not $steppablePipeline) { return }
        $steppablePipeline.End()

        __dx_record_visit $startLocation (Get-Location)
    }
}

__dx_set_alias cd Set-DxLocation

function Step-Up {
    <#
    .SYNOPSIS
        Moves up to a parent directory.
    .DESCRIPTION
        Searches the ancestors of the current directory, starting with its
        parent. Use up or .. to make the same move.
    .PARAMETER Selector
        The number of levels to climb, starting at 1, or a directory name or
        path fragment to match. Omit it to move up one level.
    .EXAMPLE
        up 2

        Moves from projects/dx/src to projects.
    .EXAMPLE
        Step-Up dx

        Moves from projects/dx/src/hooks to projects/dx.
    .INPUTS
        None.
    .OUTPUTS
        None.
    .LINK
        Set-DxLocation
    .LINK
        Undo-Location
    #>
    [CmdletBinding()]
    param([string]$Selector)
    __dx_nav_wrapper -Caller $PSCmdlet -Mode up -Selector $Selector
}

function Undo-Location {
    <#
    .SYNOPSIS
        Moves back through this session's dx directory history.
    .DESCRIPTION
        Returns to a directory you visited earlier. Use back or cd- as a
        shortcut. Redo-Location moves forward again.
    .PARAMETER Selector
        A position counting distinct directories backwards from 1, or a name
        or path fragment to match. Omit it to return to the previous directory.
    .EXAMPLE
        back 2

        Returns to the second distinct directory in the back history.
    .EXAMPLE
        Undo-Location docs

        Goes back to the directory that best matches docs.
    .INPUTS
        None.
    .OUTPUTS
        None.
    .LINK
        Redo-Location
    .LINK
        Set-RecentLocation
    #>
    [CmdletBinding()]
    param([string]$Selector)
    __dx_stack_wrapper -Caller $PSCmdlet -Mode back -Selector $Selector
}

function Redo-Location {
    <#
    .SYNOPSIS
        Moves forward through this session's dx directory history.
    .DESCRIPTION
        Revisits a directory you left with Undo-Location. Both forward and cd+
        move forward one directory by default. Recording a new visit with cd,
        up, cdr, cdf or z clears the forward history.
    .PARAMETER Selector
        A position counting distinct directories forwards from 1, or a name
        or path fragment to match. Omit it to move forward one directory.
    .EXAMPLE
        forward

        Moves forward one directory after going back.
    .EXAMPLE
        Redo-Location src

        Moves forward to the directory that best matches src.
    .INPUTS
        None.
    .OUTPUTS
        None.
    .LINK
        Undo-Location
    .LINK
        Set-DxLocation
    #>
    [CmdletBinding()]
    param([string]$Selector)
    __dx_stack_wrapper -Caller $PSCmdlet -Mode forward -Selector $Selector
}

__dx_set_alias up Step-Up
__dx_set_alias '..' Step-Up
__dx_set_alias back Undo-Location
__dx_set_alias 'cd-' Undo-Location
__dx_set_alias forward Redo-Location
__dx_set_alias 'cd+' Redo-Location

__DX_PWSH_FRECENCY_WRAPPERS__

function Set-RecentLocation {
    <#
    .SYNOPSIS
        Goes to a recently visited directory in this dx session.
    .DESCRIPTION
        Searches the back history and records the move as a new visit.
        Unlike Undo-Location, cdr clears the forward history on a new visit.
        If nothing matches, the current location stays the same.
    .PARAMETER Query
        A directory name or path fragment. The most recent visit breaks ties
        between equally good matches. Omit it to visit the previous directory.
    .EXAMPLE
        cdr docs

        Goes to the best match for docs in this session's back history.
    .EXAMPLE
        Set-RecentLocation -Query 'Client Reports'

        Finds a recently visited directory named Client Reports.
    .INPUTS
        None.
    .OUTPUTS
        None.
    .LINK
        Undo-Location
    .LINK
        Set-DxLocation
    #>
    [CmdletBinding()]
    param([string]$Query)
    $target = __dx_jump_target recents $Query
    if ($target) {
        $null = __dx_visit $target $PSCmdlet
    }
}

__dx_set_alias cdr Set-RecentLocation

function __dx_emit_completion {
    param([string[]]$Values)

    foreach ($value in $Values) {
        [System.Management.Automation.CompletionResult]::new($value, $value, 'ParameterValue', $value)
    }
}

__DX_PWSH_COMPLETION_BINDINGS__
