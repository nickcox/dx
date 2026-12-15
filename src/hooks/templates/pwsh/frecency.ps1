function Set-FrecentLocation {
    <#
    .SYNOPSIS
        Goes to the highest-ranked directory returned by zoxide.
    .DESCRIPTION
        zoxide ranks directories by how often and how recently you visit them.
        dx queries zoxide but does not record visits in its database. Enable
        zoxide shell integration to record visits. Unlike cdr, cdf and z can
        find directories visited in other sessions.
        If zoxide returns no matches, the current location stays the same.
    .PARAMETER Query
        Search text to pass to zoxide as one argument. Quote queries that
        contain spaces. Omit the query to use the highest-ranked directory
        without filtering.
    .EXAMPLE
        z docs

        Goes to the first directory zoxide lists for docs.
    .EXAMPLE
        Set-FrecentLocation -Query 'client work'

        Searches for a directory using a phrase that contains a space.
    .INPUTS
        None.
    .OUTPUTS
        None.
    .LINK
        Set-RecentLocation
    .LINK
        Set-DxLocation
    #>
    param([string]$Query)
    $target = __dx_complete_first (__dx_complete_mode -Mode frecents -Word $Query)
    if ($target) {
        __dx_push_pwd
        __dx_set_location_native @($target)
        if ($?) { __dx_push_pwd }
    }
}

__dx_set_alias cdf Set-FrecentLocation
__dx_set_alias z Set-FrecentLocation
