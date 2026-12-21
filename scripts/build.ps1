[CmdletBinding()]
param([switch]$Package, [switch]$Installer)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo +1.100.1-x86_64-pc-windows-msvc build --locked --release -p desktop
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
            throw 'ISCC.exe (Inno Setup 6) not found. Install Inno Setup from https://jrsoftware.org/isinfo.php and re-run, or compile packaging\windows\minimeters-craft.iss manually.'
        }
        & $iscc ./packaging/windows/minimeters-craft.iss
        if ($LASTEXITCODE -ne 0) { throw 'Inno Setup compile failed' }
    }
} finally { Pop-Location }
