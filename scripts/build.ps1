[CmdletBinding()]
param([switch]$Package, [switch]$Installer)
$ErrorActionPreference = 'Stop'
# rust-toolchain.toml carries the pinned channel; keep it the only copy.
$toolchainFile = Join-Path $PSScriptRoot '..\rust-toolchain.toml'
$channelMatch = Select-String -LiteralPath $toolchainFile -Pattern '^channel\s*=\s*"([^"]+)"'
if (!$channelMatch) { throw "no channel in $toolchainFile" }
$channel = $channelMatch.Matches.Groups[1].Value
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo "+${channel}-x86_64-pc-windows-msvc" build --locked --release -p desktop
    if ($LASTEXITCODE -ne 0) { throw 'Rust release build failed' }
    if ($Package) { & ./packaging/windows/package.ps1 }
    if ($Installer) {
        # Locate the Inno Setup compiler (ISCC.exe).
        $iscc = @(
            (Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
            (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
            (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe'),
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
        ) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1
        if (!$iscc) {
            throw 'ISCC.exe (Inno Setup 6) not found. Install Inno Setup from https://jrsoftware.org/isinfo.php and re-run, or compile packaging\windows\rustmeters.iss manually.'
        }
        & $iscc ./packaging/windows/rustmeters.iss
        if ($LASTEXITCODE -ne 0) { throw 'Inno Setup compile failed' }
    }
} finally { Pop-Location }
