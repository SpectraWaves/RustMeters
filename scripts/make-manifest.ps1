#Requires -Version 5.1
# Builds the auto-update manifest (latest.json / latest-beta.json) from the
# release artifacts in dist/. Asset names are frozen in
# docs/operations/release-assets.md; the app derives the same URLs from the
# tag, so a rename here would silently break updates.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string] $Version,
    [ValidateSet('stable', 'prerelease')][string] $Channel = 'stable',
    [string] $DistDir,
    [string] $OutFile,
    [string] $Notes = '',
    [switch] $Mandatory,
    [string] $Repo = 'SpectraWaves/minimeters-craft'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
    throw "Invalid version '$Version' (expected X.Y.Z with optional -prerelease suffix)"
}
if (!$DistDir) {
    $DistDir = Join-Path (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path 'dist'
}
if (!$OutFile) {
    $leaf = if ($Channel -eq 'prerelease') { 'latest-beta.json' } else { 'latest.json' }
    $OutFile = Join-Path $DistDir $leaf
}
$utf8 = [System.Text.UTF8Encoding]::new($false)
$tag = "v$Version"

function New-Asset {
    param([string] $Kind, [string] $Name)
    $path = Join-Path $DistDir $Name
    if (!(Test-Path -LiteralPath $path)) { throw "Missing release artifact: $path" }
    $item = Get-Item -LiteralPath $path
    [ordered]@{
        kind = $Kind
        name = $Name
        url = "https://github.com/$Repo/releases/download/$tag/$Name"
        sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        size = $item.Length
    }
}

$manifest = [ordered]@{
    schema_version = 1
    version = $Version
    channel = $Channel
    published_at = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    mandatory = [bool]$Mandatory
    notes = $Notes
    notes_url = "https://github.com/$Repo/releases/tag/$tag"
    assets = @(
        (New-Asset 'inno-setup' "MiniMetersCraft-$Version-setup.exe"),
        (New-Asset 'portable-zip' "RustAudioMeter-$Version-windows-x86_64.zip")
    )
}

$json = $manifest | ConvertTo-Json -Depth 5
[IO.File]::WriteAllText($OutFile, $json + "`n", $utf8)
Write-Output "$OutFile ($Version, $Channel)"
