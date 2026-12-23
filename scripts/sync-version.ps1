#Requires -Version 5.1
# Syncs one version string into the two places that carry it: the workspace
# version in Cargo.toml (source of the portable zip name via cargo metadata)
# and the Inno Setup defines in packaging\windows\minimeters-craft.iss.
# Release flow runs this with the pushed tag before building; a re-run with
# the same version is a no-op.
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory = $true)][string] $Version,
    [string] $Root
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
    throw "Invalid version '$Version' (expected X.Y.Z with optional -prerelease suffix)"
}
if ($Version -match '^[0-9]+\.[0-9]+\.[0-9]+-') {
    $core = $Version.Split('-')[0]
} else {
    $core = $Version
}
$versionInfo = "$core.0"

if (!$Root) {
    $Root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
}
$utf8 = [System.Text.UTF8Encoding]::new($false)

function Set-FileVersion {
    param(
        [string] $Path,
        [string] $Pattern,
        [string] $Replacement,
        [string] $Label
    )
    if (!(Test-Path -LiteralPath $Path)) { throw "Missing $Label file: $Path" }
    $text = [IO.File]::ReadAllText($Path)
    $count = ([regex]::Matches($text, $Pattern)).Count
    if ($count -ne 1) { throw "Expected exactly one $Label match in $Path, found $count" }
    $newText = [regex]::Replace($text, $Pattern, $Replacement)
    if ($newText -eq $text) {
        Write-Output "$Path`: $Label already at $Version"
        return
    }
    if ($PSCmdlet.ShouldProcess($Path, $Label)) {
        [IO.File]::WriteAllText($Path, $newText, $utf8)
    }
    Write-Output "$Path`: $Label -> $Version"
}

$cargoToml = Join-Path $Root 'Cargo.toml'
Set-FileVersion -Path $cargoToml `
    -Pattern '(?m)^(\[workspace\.package\][\s\S]*?^version = )"[^"]*"' `
    -Replacement ('${1}"' + $Version + '"') `
    -Label 'workspace version'

$iss = Join-Path $Root 'packaging\windows\minimeters-craft.iss'
Set-FileVersion -Path $iss `
    -Pattern '(?m)^(#define MyAppVersion )"[^"]*"' `
    -Replacement ('${1}"' + $Version + '"') `
    -Label 'MyAppVersion'
Set-FileVersion -Path $iss `
    -Pattern '(?m)^(VersionInfoVersion=)[0-9][0-9A-Za-z.-]*' `
    -Replacement ('${1}' + $versionInfo) `
    -Label 'VersionInfoVersion'
