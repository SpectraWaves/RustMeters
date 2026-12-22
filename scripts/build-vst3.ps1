[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo build --release --locked -p minimeters-vst3
    if ($LASTEXITCODE) { throw 'VST3 build failed' }
    $meta = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo metadata failed' }
    $bundle = Join-Path (Get-Location) 'dist/MiniMetersCraftTap.vst3'
    $binary = Join-Path $bundle 'Contents/x86_64-win'
    $licenses = Join-Path $bundle 'Contents/Resources/licenses'
    New-Item -ItemType Directory -Force $binary,$licenses | Out-Null
    Copy-Item -LiteralPath (Join-Path $meta.target_directory 'release/minimeters_vst3.dll') -Destination (Join-Path $binary 'MiniMetersCraftTap.vst3') -Force
    Copy-Item -LiteralPath 'LICENSE' -Destination (Join-Path $licenses 'PROJECT-APACHE-2.0.txt') -Force
    foreach ($name in @('vst3','com-scrape-types','rtrb')) {
        $package = $meta.packages | Where-Object name -eq $name
        $source = Split-Path -Parent $package.manifest_path
        foreach ($file in Get-ChildItem -LiteralPath $source -File | Where-Object Name -Match '^(LICENSE|NOTICE|COPYING)') {
            Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $licenses ($name + '-' + $file.Name + '.txt')) -Force
        }
    }
    Compress-Archive -LiteralPath $bundle -DestinationPath 'dist/MiniMetersCraftTap-windows-x86_64.zip' -Force
    Write-Output "Built $bundle"
} finally { Pop-Location }
