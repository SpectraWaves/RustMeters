# CPU benchmark protocol (not yet executed)
Purpose: measure audio/DSP cost, idle loops and correctness under overload. All numbers below are targets/planning, not measurements.

## Setup
Record machine, CPU model/core count/SIMD, clock/power plan, OS build, driver, rustc -Vv, git commit, Cargo.lock, release profile/features, endpoint/buffer, screen resolution/refresh. Close noisy background tasks; 5s warmup, 60s run ×3; active nominal 10 min and soak 60 min. Keep same seeded sample stream/config for A/B. Separate real device and deterministic generator tests.
| Case | Conditions | Metrics / target |
|---|---|---|
| CPU-01 idle | stopped capture, window static | median ≤1%, p95 ≤3% one core |
| CPU-02 silent active | capture on, actual silence | log CPU/FPS/queue; no spin |
| CPU-03 nominal | 48k stereo, N4096 H1024, 3 meters 60fps | ≤15% median single-core stretch, zero drops 10 min |
| CPU-04 stress | Fs 44.1/48/96/192k if supported, N1024/4096/8192/16384, overlap 50/75/87.5% | p99 DSP < 50% hop duration; overload gaps |
| CPU-05 FFT microbench | cached plan scratch, same seeded samples | p50/p95/p99, throughput; compare scalar vs default SIMD |
| CPU-06 disruption | resize + source switch + artificial worker slowdown | no RT blocking; recover/clear gap |
| CPU-07 soak | nominal 60 min | RSS ≤200 MiB target, no unbounded growth |
| CPU-08 callback hot path | instrumented allocation/mutex audit | zero heap allocation, blocking lock, file IO, logs |

CPU core-normalized = 100 × process CPU time / elapsed wall time (100% = one full logical core). Report OS process percentage separately if applicable. Percentiles across fixed sampling intervals; don't compare mixed definitions. Instrument DSP wall-clock per hop; capture callback duration via low-cost opt-in instrumentation; evaluate jitter. E2E pulse test with audio reference and display timing; p50,p95 target ≤120ms at nominal config, state method.

## Tools
Criterion for microbench, Windows Performance Recorder/Analyzer or Tracy for thread profile, release logs outside callback, OS process metrics, allocation testing. Commands after actual app exists:
    cargo bench -p dsp-core
    cargo test -p analysis-engine
    cargo run --release -p desktop

## Result template
| Run | Git/config | CPU median/p95 | DSP p99 | drops | RSS | Pass? |
|---|---|---|---|---|---|---|
| CPU-01..08 | pending | pending | pending | pending | pending | NOT RUN |

Acceptance: compare logs and traces with PRD NFRs; record failed targets, corrective action and rerun identical workload.
