[CmdletBinding()]
param([switch]$Audit, [switch]$Smoke)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
function Invoke-CargoCheck {
    & cargo +1.100.1-x86_64-pc-windows-msvc @args
    if ($LASTEXITCODE -ne 0) { throw "cargo $args failed" }
}
try {
    Invoke-CargoCheck fmt --all '--' --check
    Invoke-CargoCheck check --workspace --all-targets --locked --target x86_64-pc-windows-msvc
    Invoke-CargoCheck clippy --workspace --all-targets --all-features --locked '--' -D warnings
    Invoke-CargoCheck test --workspace --all-features --locked
    Invoke-CargoCheck test -p dsp-core --no-default-features --locked
    if ($env:EBU_TEST_DIR) {
        Invoke-CargoCheck test --locked --release -p analysis-engine --test ebu_reference '--' --ignored
    }
    if ($Audit) {
        Invoke-CargoCheck deny check
        Invoke-CargoCheck audit
    }
    if ($Smoke) { Invoke-CargoCheck run --release --locked -p desktop '--' --smoke }
} finally { Pop-Location }
