[CmdletBinding()]
param(
    [ValidateSet('Idle','Silence','Nominal','Extended','Stress','FFT','Disruption','Soak')]
    [string]$Case = 'Nominal',
    [ValidateSet('Auto','dx12','vulkan')][string]$Backend = 'Auto',
    [ValidateRange(1,86400)][int]$Seconds = 60,
    [ValidateRange(1,20)][int]$Repeats = 3,
    [ValidateSet(30,60,120)][int]$Fps = 60,
    [switch]$NoBuild
)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
$previousBackend = $env:WGPU_BACKEND
try {
    if ($Backend -ne 'Auto') { $env:WGPU_BACKEND = $Backend }
    if (!$NoBuild) { & ./scripts/build.ps1 }
    $out = Join-Path $PWD ("benchmarks/results/{0}-{1:yyyyMMdd-HHmmss-fff}" -f $Case,(Get-Date))
    New-Item -ItemType Directory -Path $out | Out-Null
    $metadata = [ordered]@{
        Case=$Case; Platform='x86_64-pc-windows-msvc'; Mode='release'; Backend=$env:WGPU_BACKEND
        OS=(Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber)
        CPU=(Get-CimInstance Win32_Processor | Select-Object Name,NumberOfLogicalProcessors,MaxClockSpeed)
        GPU=(Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,CurrentRefreshRate,CurrentHorizontalResolution,CurrentVerticalResolution)
        PowerPlan=(powercfg /getactivescheme); Toolchain=(rustc -Vv)
        Git=(git rev-parse --verify --quiet HEAD); Lock=(Get-FileHash Cargo.lock).Hash
        Binary=(Get-FileHash target/release/desktop.exe).Hash
    }
    $metadata | ConvertTo-Json -Depth 4 | Set-Content "$out/machine.json"
    if ($Case -eq 'FFT' -or $Case -eq 'Stress') {
        if ($Case -eq 'Stress') {
            cargo bench --locked -p analysis-engine --bench hops | Tee-Object "$out/hops.txt"
        } else {
            cargo bench --locked -p dsp-core | Tee-Object "$out/planner.txt"
            if ($LASTEXITCODE) { throw 'DSP benches failed' }
            cargo bench --locked -p dsp-core --no-default-features --features filters | Tee-Object "$out/scalar.txt"
        }
        if ($LASTEXITCODE) { throw 'Benchmark failed' }
        return
    }
    if ($Case -eq 'Soak') { $Repeats=1; $Seconds=3600 }
    $parameters = @('--seconds',"$Seconds",'--warmup','5','--fps',"$Fps")
    switch ($Case) {
        'Idle' {}
        'Silence' { $parameters += '--silence' }
        'Extended' { $parameters += @('--demo','--extended') }
        'Disruption' { $parameters = @('--smoke') }
        default { $parameters += '--demo' }
    }
    for ($run=1; $run -le $Repeats; $run++) {
        $prefix=Join-Path $out "run-$run"
        $parameters -join ' ' | Set-Content "$prefix-args.txt"
        $process=Start-Process -FilePath (Resolve-Path target/release/desktop.exe).Path -ArgumentList $parameters -WindowStyle Hidden -PassThru -RedirectStandardOutput "$prefix.log" -RedirectStandardError "$prefix-errors.log"
        $clock=[Diagnostics.Stopwatch]::StartNew()
        $lastTime=0.0
        $lastCpu=0.0
        $samples = while (!$process.WaitForExit(1000)) {
            $process.Refresh()
            if ($process.HasExited) { break }
            $now=$clock.Elapsed.TotalSeconds
            $cpu=$process.TotalProcessorTime.TotalSeconds
            if ($lastTime -ge 5.0) {
                [pscustomobject]@{
                    Seconds=[math]::Round($now,3)
                    OneCorePercent=[math]::Round(100*($cpu-$lastCpu)/($now-$lastTime),3)
                    WorkingSetMiB=[math]::Round($process.WorkingSet64/1MB,2)
                }
            }
            $lastTime=$now
            $lastCpu=$cpu
        }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw "Desktop benchmark failed. See $prefix-errors.log" }
        if ($samples) {
            $samples | Export-Csv -NoTypeInformation "$prefix-samples.csv"
            $sorted=@($samples.OneCorePercent | Sort-Object)
            $summary=[pscustomobject]@{
                Samples=$sorted.Count
                CPU50=$sorted[[math]::Ceiling(0.50*$sorted.Count)-1]
                CPU95=$sorted[[math]::Ceiling(0.95*$sorted.Count)-1]
                PeakSampledMiB=($samples.WorkingSetMiB | Measure-Object -Maximum).Maximum
            }
            $summary | ConvertTo-Json | Set-Content "$prefix-summary.json"
            $summary
        }
        Get-Content "$prefix.log"
    }
    Write-Output $out
} finally {
    $env:WGPU_BACKEND=$previousBackend
    Pop-Location
}
