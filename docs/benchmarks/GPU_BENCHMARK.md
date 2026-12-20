# GPU benchmark protocol (not yet executed)
Purpose: profile GPU rendering/surface pacing/upload separately from DSP. Record GPU model, backend, VRAM, driver, OS, resolution, DPI, vsync/refresh, commit and dependency lockfile. Validate timestamps support; GPU timing asynchronous query readback outside frame hot path. If unsupported use external profiler or mark unavailable, not CPU time labeled GPU.
## Cases
| ID | Workload | Metrics / goal |
|---|---|---|
| GPU-01 | idle static/capture off | no continuous redraw; draw count near zero |
| GPU-02 | 1280×720, 3 meters, 60fps | CPU frame p95 ≤16.7ms; GPU pass p95 ≤8ms target |
| GPU-03 | 120Hz optional, 4K resize | frametime/dropped presentation; no promise hardware passes |
| GPU-04 | spectrogram N4096/H1024, 10s circular history | upload scales with new columns, no full reupload; history ≤32 MiB |
| GPU-05 | history wrap, color map changes, DPI/resize | no artifacts/pipeline rebuild storm |
| GPU-06 | minimize/restore, device/surface loss simulation | no spin or audio blocking; recovery |
| GPU-07 | DX12 and Vulkan, iGPU/dGPU | supported adapter/device, graceful unsupported status |
| GPU-08 | 60min active | VRAM/RSS stable; record actual memory method |

Warmup 5s, 60s ×3 per case, soak 60min. Track CPU render prep, submit time, present wait, GPU pass, actual present intervals, draw count, texture upload bytes/frame, memory allocation errors. Record backend/feature flags. Capture RenderDoc (where supported) or vendor profiler; compare with app telemetry. Vsync may cap FPS unrelated to GPU execution. For end-to-end latency, use timestamped synthetic impulse and externally observed display when possible; include audio source/buffer delay.

## Result template
| Run | Backend/config | FPS | CPU frame p95 | GPU p95 | Upload B/frame | memory | Pass? |
|---|---|---|---|---|---|---|---|
| GPU-01..08 | pending | pending | pending | pending | pending | pending | NOT RUN |
Gate: compare to PRD NFRs, rerun after fixes. No invented results or MiniMeters performance claims.
