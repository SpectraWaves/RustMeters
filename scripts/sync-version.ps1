#Requires -Version 5.1
# Syncs one version string into all manifests and packaging files that carry it:
#   - Cargo.toml ([workspace.package] + internal path dependencies)
#   - crates/vst3-plugin/Cargo.toml and crates/plugin-bridge/Cargo.toml
#   - packaging/windows/rustmeters.iss
#   - packaging/arch/PKGBUILD and packaging/rpm/rustmeters.spec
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
$archVersion = $Version.Replace('-', '_')
$rpmVersion = $Version.Replace('-', '~')

if (!$Root) {
    $Root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
}
$utf8 = [System.Text.UTF8Encoding]::new($false)

function Set-FileVersion {
    param(
        [string] $Path,
        [string] $Pattern,
        [string] $Replacement,
        [string] $Value,
        [string] $Label,
        [switch] $AllowMultiple
    )
    if (!(Test-Path -LiteralPath $Path)) { throw "Missing $Label file: $Path" }
    $text = [IO.File]::ReadAllText($Path)
    $count = ([regex]::Matches($text, $Pattern)).Count
    if ($AllowMultiple) {
        if ($count -lt 1) { throw "Expected at least one $Label match in $Path, found $count" }
    } else {
        if ($count -ne 1) { throw "Expected exactly one $Label match in $Path, found $count" }
    }
    $newText = [regex]::Replace($text, $Pattern, $Replacement)
    if ($newText -eq $text) {
        Write-Output "$Path`: $Label already at $Value"
        return
    }
    if ($PSCmdlet.ShouldProcess($Path, $Label)) {
        [IO.File]::WriteAllText($Path, $newText, $utf8)
    }
    Write-Output "$Path`: $Label -> $Value"
}

$pathDepPattern = '(?m)(^\s*[\w-]+\s*=\s*\{\s*version\s*=\s*)"[^"]*"(,\s*path\s*=\s*"[^"]*")'
$pathDepReplacement = '${1}"' + $Version + '"${2}'

$cargoToml = Join-Path $Root 'Cargo.toml'
Set-FileVersion -Path $cargoToml `
    -Pattern '(?m)^(\[workspace\.package\][\s\S]*?^version = )"[^"]*"' `
    -Replacement ('${1}"' + $Version + '"') `
    -Value $Version `
    -Label 'workspace version'
Set-FileVersion -Path $cargoToml `
    -Pattern $pathDepPattern `
    -Replacement $pathDepReplacement `
    -Value $Version `
    -Label 'workspace internal deps' `
    -AllowMultiple

foreach ($rel in @('crates\vst3-plugin\Cargo.toml', 'crates\plugin-bridge\Cargo.toml')) {
    Set-FileVersion -Path (Join-Path $Root $rel) `
        -Pattern $pathDepPattern `
        -Replacement $pathDepReplacement `
        -Value $Version `
        -Label "$rel internal deps" `
        -AllowMultiple
}

$iss = Join-Path $Root 'packaging\windows\rustmeters.iss'
Set-FileVersion -Path $iss `
    -Pattern '(?m)^(#define MyAppVersion )"[^"]*"' `
    -Replacement ('${1}"' + $Version + '"') `
    -Value $Version `
    -Label 'MyAppVersion'
Set-FileVersion -Path $iss `
    -Pattern '(?m)^(VersionInfoVersion=)[0-9][0-9A-Za-z.-]*' `
    -Replacement ('${1}' + $versionInfo) `
    -Value $versionInfo `
    -Label 'VersionInfoVersion'

$pkgbuild = Join-Path $Root 'packaging\arch\PKGBUILD'
Set-FileVersion -Path $pkgbuild `
    -Pattern '(?m)^(pkgver=)[0-9][0-9A-Za-z._]*' `
    -Replacement ('${1}' + $archVersion) `
    -Value $archVersion `
    -Label 'PKGBUILD pkgver'

$spec = Join-Path $Root 'packaging\rpm\rustmeters.spec'
Set-FileVersion -Path $spec `
    -Pattern '(?m)^(Version:\s+)[0-9][0-9A-Za-z.~]*' `
    -Replacement ('${1}' + $rpmVersion) `
    -Value $rpmVersion `
    -Label 'RPM Version'
