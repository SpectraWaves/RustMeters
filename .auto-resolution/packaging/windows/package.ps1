#Requires -Version 5.1
# Run after cargo build --locked --release -p desktop. The package step is offline.
[CmdletBinding()]
param([string] $Binary)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -AssemblyName System.IO.Compression
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$target = 'x86_64-pc-windows-msvc'
$utf8 = [System.Text.UTF8Encoding]::new($false)

# A few published archives omit the license files from their repository root.
# Match the archive's .cargo_vcs_info.json to that exact revision. The two
# egui revisions and the two RustAudio revisions have identical license texts.
$upstream = @{
    '4c9460b644b27168d16fdadf646f4390aab2250f' = @('egui', 'emilk/egui')
    '21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67' = @('egui', 'emilk/egui')
    'f3026222559c7f5f46d8f25cb7404de68eb149f0' = @('accesskit', 'AccessKit/accesskit')
    '221b81038c528bf3fc364a8ab5cc4b2e52f7dbfc' = @('dasp', 'RustAudio/dasp')
    '97c3bb9b2363c0b46ac1633858bf1054fd02a980' = @('dasp', 'rustaudio/sample')
    '8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4' = @('rspirv', 'gfx-rs/rspirv')
    '8271551172eb6fa4cba47369aedd93790c623df9' = @('profiling', 'aclysma/profiling')
}

function Add-PackageText($Archive, [string]$Name, [string]$Text) {
    $writer = [System.IO.StreamWriter]::new($Archive.CreateEntry($Name).Open(), $utf8)
    try { $writer.Write($Text) } finally { $writer.Dispose() }
}

function Get-SpdxId([string]$Key) {
    return 'SPDXRef-Package-' + ($Key -replace '[^A-Za-z0-9.-]', '-')
}

function New-SpdxLink([string]$From, [string]$Kind, [string]$To) {
    [ordered]@{ spdxElementId = $From; relationshipType = $Kind; relatedSpdxElement = $To }
}

function Add-PackageLicenseFiles($Package, [string]$Directory, $Notices) {
    $source = Split-Path -Parent $Package.manifest_path
    $prefix = "licenses/$Directory/"
    $hasLicense = $false
    foreach ($file in Get-ChildItem -LiteralPath $source -Recurse -File) {
        $relative = $file.FullName.Substring($source.Length + 1).Replace('\','/')
        $license = $file.Name -match '^(LICEN[SC]E|COPYING|UNLICENSE)([._-]|$)'
        if ($license -or $file.Name -match '^(NOTICE|COPYRIGHT)([._-]|$)' -or $relative -like 'fonts/*.txt') {
            if ($license -and $file.DirectoryName -eq $source) { $hasLicense = $true }
            $name = $relative -replace '\.md$', '.txt'
            if ($name -notmatch '\.txt$') { $name += '.txt' }
            $entries.Add($prefix + $name, $file.FullName)
        }
    }
    if (!$hasLicense) {
        $info = Get-Content -Raw -LiteralPath (Join-Path $source '.cargo_vcs_info.json') | ConvertFrom-Json
        $rev = $info.git.sha1
        if (!$upstream.ContainsKey($rev)) { throw "No license text available for $Directory at $rev" }
        $folder, $repo = $upstream[$rev]
        $files = @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot "upstream/$folder") -File -Filter 'LICENSE*.txt')
        if (!$files.Count) { throw "Missing upstream license files for $Directory" }
        $Notices.Add("  License source: https://github.com/$repo/tree/$rev")
        foreach ($file in $files) { $entries.Add($prefix + $file.Name, $file.FullName) }
    }
    if ($Package.name -eq 'epaint_default_fonts') {
        # These copyright and trademark notices come from the TTF name tables.
        $Notices.Add('  Hack Regular: Copyright (c) 2018 Source Foundry Authors / Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved.')
        $Notices.Add('  Ubuntu Light: Copyright 2011 Canonical Ltd. Licensed under the Ubuntu Font Licence 1.0')
        $Notices.Add('  Ubuntu and Canonical are registered trademarks of Canonical Ltd.')
        foreach ($fontLicense in 'Hack-Regular.txt','UFL.txt','OFL.txt') {
            if (!$entries.Contains($prefix + 'fonts/' + $fontLicense)) { throw "Missing $fontLicense" }
        }
    }
    $Notices.Add("  License files: $prefix")
}

# Metadata supplies exact package identities. Its feature resolution includes
# other workspace members, so take active edges from just the desktop tree.
Push-Location -LiteralPath $root
try {
    $metadataText = cargo metadata --locked --offline --format-version 1 --filter-platform $target
    if ($LASTEXITCODE) { throw 'cargo metadata failed' }
    $metadata = $metadataText | ConvertFrom-Json
    $tree = cargo tree --color never --locked --offline --package desktop --target $target --edges normal --prefix depth --format '|{p}'
    if ($LASTEXITCODE) { throw 'cargo tree failed' }
} finally { Pop-Location }

if (!$Binary) { $Binary = Join-Path $metadata.target_directory 'release/desktop.exe' }
$exe = (Get-Item -LiteralPath $Binary).FullName
$lock = Join-Path $root 'Cargo.lock'
$crateHashes = @{}
$pattern = '(?m)^name = "([^"]+)"\s+version = "([^"]+)"\s+source = "registry\+https://github.com/rust-lang/crates.io-index"\s+checksum = "([a-f0-9]{64})"'
foreach ($item in [regex]::Matches([IO.File]::ReadAllText($lock),$pattern)) {
    $crateHashes[$item.Groups[1].Value + '@' + $item.Groups[2].Value] = $item.Groups[3].Value
}
$byName = @{}
foreach ($p in $metadata.packages) { $byName.Add("$($p.name)@$($p.version)", $p) }
$active = @{}
$parents = @{}
$edges = @{}
foreach ($row in $tree) {
    if ($row -notmatch '^(\d+)\|([\w-]+) v(\S+)') { throw "Unexpected cargo tree row: $row" }
    $depth = [int]$Matches[1]
    $key = $Matches[2] + '@' + $Matches[3]
    if (!$byName.ContainsKey($key)) { throw "Unresolved cargo package $key" }
    $active[$key] = $byName[$key]
    $parents[$depth] = $key
    if ($depth -gt 0) {
        $from = $parents[$depth - 1]
        $edges["$from $key"] = New-SpdxLink (Get-SpdxId $from) 'DEPENDS_ON' (Get-SpdxId $key)
    }
}
$desktop = $active[$parents[0]]
if ($desktop.name -ne 'desktop') { throw 'Expected desktop at the root of the tree' }
$base = "RustAudioMeter-$($desktop.version)-windows-x86_64"
$entries = [ordered]@{ 'desktop.exe' = $exe; 'Cargo.lock' = $lock }
$config = Join-Path $root 'config'
foreach ($f in Get-ChildItem -LiteralPath $config -File -Recurse -Filter '*.toml') {
    $entries.Add($f.FullName.Substring($root.Length+1).Replace('\','/'), $f.FullName)
}
if (!$entries.Contains('config/default.toml')) { throw 'Missing default configuration' }

$notices = [Collections.Generic.List[string]]::new()
$notices.Add("Rust Audio Meter $($desktop.version) / $target")
$notices.Add('Third-party software and bundled font notices')
$notices.Add('Scope: normal dependencies of desktop from the locked Cargo graph for this target.')
$notices.Add('Includes procedural macros. Excludes build-only and test-only dependencies, the compiler, system libraries and drivers.')
$notices.Add('License expressions are package declarations. Review the license texts and upstream notices before distribution.')
$thirdParty = 0
$packages = foreach ($key in $active.Keys | Sort-Object) {
    $p = $active[$key]
    $declared = if ($p.license) { $p.license -replace '/', ' OR ' } else { 'NOASSERTION' }
    $record = [ordered]@{
        SPDXID = Get-SpdxId $key
        name = $p.name
        versionInfo = $p.version
        downloadLocation = 'NOASSERTION'
        primaryPackagePurpose = if ($p.name -eq 'desktop') { 'APPLICATION' } else { 'LIBRARY' }
        filesAnalyzed = $false
        licenseDeclared = $declared
        licenseConcluded = 'NOASSERTION'
        copyrightText = 'NOASSERTION'
    }
    if ($p.source) {
        if ($p.source -ne 'registry+https://github.com/rust-lang/crates.io-index' -or !$crateHashes.ContainsKey($key)) {
            throw "Missing verified crates.io lockfile identity for $key"
        }
        $version = [Uri]::EscapeDataString($p.version)
        $record.downloadLocation = "https://crates.io/api/v1/crates/$($p.name)/$version/download"
        $record.checksums = @([ordered]@{ algorithm = 'SHA256'; checksumValue = $crateHashes[$key] })
        $record.externalRefs = @([ordered]@{
            referenceCategory = 'PACKAGE-MANAGER'
            referenceType = 'purl'
            referenceLocator = "pkg:cargo/$($p.name)@$version"
        })
        $notices.Add('')
        $notices.Add("$($p.name) $($p.version)  |  $declared")
        $notices.Add("  Source: $($record.downloadLocation)")
        Add-PackageLicenseFiles $p "$($p.name)-$($p.version)" $notices
        $thirdParty++
    }
    $record
}
$desktopId = Get-SpdxId $parents[0]
$checksums = foreach ($algorithm in 'SHA1','SHA256') {
    $digest = (Get-FileHash -LiteralPath $exe -Algorithm $algorithm).Hash.ToLowerInvariant()
    [ordered]@{ algorithm = $algorithm; checksumValue = $digest }
}
$sbom = [ordered]@{
    spdxVersion = 'SPDX-2.3'
    dataLicense = 'CC0-1.0'
    SPDXID = 'SPDXRef-DOCUMENT'
    name = $base
    documentNamespace = "https://spdx.org/spdxdocs/$base-$([guid]::NewGuid())"
    creationInfo = [ordered]@{
        created = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ', [Globalization.CultureInfo]::InvariantCulture)
        creators = @('Tool: RustAudioMeter-package.ps1')
        comment = "Cargo.lock normal edges for desktop on $target. Build/test-only dependencies and system libraries excluded."
    }
    packages = @($packages)
    files = @([ordered]@{
        SPDXID = 'SPDXRef-Executable'
        fileName = './desktop.exe'
        fileTypes = @('BINARY')
        checksums = @($checksums)
        licenseConcluded = 'NOASSERTION'
        copyrightText = 'NOASSERTION'
    })
    relationships = @(
        New-SpdxLink 'SPDXRef-DOCUMENT' 'DESCRIBES' $desktopId
        New-SpdxLink 'SPDXRef-Executable' 'GENERATED_FROM' $desktopId
        foreach ($edge in $edges.Keys | Sort-Object) { $edges[$edge] }
    )
}
$dist = [IO.Directory]::CreateDirectory((Join-Path $root 'dist')).FullName
$destination = Join-Path $dist "$base.zip"
$temp = Join-Path $dist "$base-$([guid]::NewGuid()).tmp"
try {
    $archive = [IO.Compression.ZipFile]::Open($temp,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($path in $entries.Keys) {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $entries[$path], $path)
        }
        Add-PackageText $archive 'THIRD_PARTY_NOTICES.txt' ($notices -join [Environment]::NewLine)
        Add-PackageText $archive 'sbom.spdx.json' ($sbom | ConvertTo-Json -Depth 10)
    } finally { $archive.Dispose() }

    # Check that the executable in the finished archive matches the SBOM.
    $archive = [IO.Compression.ZipFile]::OpenRead($temp)
    try {
        if ($archive.Entries.Count -ne $entries.Count + 2) { throw 'Incomplete archive' }
        $stream = $archive.GetEntry('desktop.exe').Open()
        try { $hash = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
        finally { $stream.Dispose() }
        if ($hash -ne $checksums[1].checksumValue) { throw 'Executable changed during packaging' }
    } finally { $archive.Dispose() }

    if (Test-Path -LiteralPath $destination) { [IO.File]::Replace($temp, $destination, [NullString]::Value) }
    else { [IO.File]::Move($temp, $destination) }
    $digest = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$destination.sha256", "$digest  $base.zip" + [Environment]::NewLine, $utf8)
    Write-Output "$destination ($thirdParty third-party packages, $($edges.Count) normal dependency edges)"
} finally {
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp }
}
