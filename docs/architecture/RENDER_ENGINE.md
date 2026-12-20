# Render engine architecture
Renderer on main/winit thread; GPU Device/Queue/Surface, pipeline cache and persistent texture/buffer ownership. DSP never waits for renderer. egui only input/settings/layout/labels; custom WGSL for meters. Single GPU surface/device, one submit per frame where reasonable.
## Components
| Module | Ownership/role |
|---|---|
| backend | adapter/device/surface initialization, capabilities, errors |
| frame_scheduler | visible/live/hidden/idle pacing, deadline updates |
| resources | stable vertex/index/uniform buffers, history texture, staging |
| spectrum | map calibrated values to geometry, AA |
| spectrogram | upload chronological columns and gap flags, LUT shader |
| waveform | min-max envelope mesh |
| ui integration | egui-winit events, egui-wgpu paint, settings/layout |
## Frame lifecycle
Acquire latest analysis by nonblocking handoff; drain bounded columns → update only changed GPU resources → draw meters/grid → draw egui overlay → submit/present. Redraw only for live animation or dirty input; Wait/WaitUntil. On hidden skip rendering; no forced GPU work for static. Handle zero size, DPI/focus, surface lost/outdated/timeout, device lost, shader validation and shutdown with clear status. Do not block audio while recreating GPU.
## Resource policy
Preallocate history + staging based on device limits and configured N/time; no full texture shift or per-frame pipeline rebuild. 10s default ≈2 MiB raw half-float history per configured single stream. Feature-check texture filterability and timestamp query support. Explicit WGSL uniform alignment and colorspace. Cache grid geometry; bound geometry by viewport resolution.
## Acceptance
No stale buffer read, wrap correct, high DPI, resize, minimize/restore, driver/backend smoke. GPU p95/pass and CPU frame metrics separated, verify VRAM/RSS trend; see [GPU benchmark](../benchmarks/GPU_BENCHMARK.md).
