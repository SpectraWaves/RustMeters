[CmdletBinding()]
param([switch]$Package)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo +1.100.1-x86_64-pc-windows-msvc build --locked --release -p desktop
    if ($LASTEXITCODE -ne 0) { throw 'Rust release build failed' }
    if ($Package) { & ./packaging/windows/package.ps1 }
} finally { Pop-Location }
