# Library catalog — Rust native
**Snapshot 20-12-2026:** version numbers are candidates observed in public docs, not a resolved Cargo.lock. V = version/behavior observed; C = candidate, requires M0. Avoid unnecessary direct dependencies.
| Crate | Version baseline | Purpose | Stage | Documentation |
|---|---|---|---|---|
| cpal | 0.18.2 V | audio input, device negotiation | M1 | https://docs.rs/cpal/0.18.2/cpal/ |
| wasapi | 0.28.0 V | Windows loopback, events | M1 | https://docs.rs/wasapi/0.28.0/wasapi/ |
| rtrb | 0.4.1 V | bounded SPSC, chunks | M1 | https://docs.rs/rtrb/0.4.1/rtrb/ |
| realfft | 3.5.1 V | real FFT, scratch | M2 | https://docs.rs/realfft/3.5.1/realfft/ |
| rustfft | 6.4.1 V | SIMD FFT backend, normally transitive via realfft | M2 | https://docs.rs/rustfft/6.4.1/rustfft/ |
| wgpu | 30.0.0 V | GPU abstraction | M0/M3 | https://docs.rs/wgpu/30.0.0/wgpu/ |
| winit | 0.30.13 V | native window/events | M0/M3 | https://docs.rs/winit/0.30.13/winit/ |
| egui | 0.38.1 V | controls/preferences | M3 | https://docs.rs/egui/0.38.1/egui/ |
| egui-wgpu | 0.38.1 V | UI GPU integration | M3 | https://docs.rs/crate/egui-wgpu/0.38.1 |
| egui-winit | 0.38.1 V | UI events | M3 | https://docs.rs/crate/egui-winit/0.38.1 |
| bytemuck | 1.25 family V | POD GPU buffer layout | M3 | https://docs.rs/bytemuck/ |
| serde + toml | resolve at M0 C | settings schema/config | M3 | https://docs.rs/serde/ ; https://docs.rs/toml/ |
| tracing | resolve at M0 C | diagnostics off callback | M1 | https://docs.rs/tracing/ |
| thiserror | resolve at M0 C | typed errors | M0 | https://docs.rs/thiserror/ |
| pollster | resolve at M0 C | GPU startup helper if needed | M0 | https://docs.rs/pollster/ |
| biquad | 0.6.0 V | IIR filter/crossover | M4 | https://docs.rs/biquad/0.6.0/biquad/ |
| ebur128 | 0.1.11 V | loudness/true peak | M4 | https://docs.rs/crate/ebur128/0.1.11 |
| criterion | resolve at M0 C | DSP microbench (dev-only) | M2 | https://docs.rs/criterion/ |
| tracy-client | optional C | profiling (dev feature) | M3 | https://docs.rs/tracy-client/ |
| rubato | optional C | resampling/drift when needed | M5 | https://docs.rs/rubato/ |
| pitch-detection | optional C | scope pitch tracking | M4 | https://docs.rs/pitch-detection/ |
| symphonia/hound | optional C | file decoding/WAV recording | M5 | https://docs.rs/symphonia/ ; https://docs.rs/hound/ |
| glam/glyphon/lyon | optional C | math/text/tessellation if egui/custom mesh insufficient | later | https://docs.rs/glam/ ; https://docs.rs/glyphon/ ; https://docs.rs/lyon/ |

## Build setup
Rust stable MSVC + VS C++ Build Tools/Windows SDK, GPU driver, Git. Pin tested toolchain after M0. cargo fmt/clippy/test, cargo tree, cargo deny/audit, Criterion, RenderDoc / platform GPU tooling. No async runtime needed for MVP: native event loop + worker threads. Do not install all candidates blindly.

## Per-crate evaluation
- Audio backend: sample formats, rate, channels, device change, real hardware, error callbacks.
- rtrb: full/empty behavior and chunk APIs; T should be Copy/no allocating payload; no implicit waiting.
- RealFFT: preallocate input/output/scratch; input mutated by FFT, calibrate ourselves.
- wgpu: texture formats/limits/backend features, shader validation, startup and lost-device recovery.
- Egui integrations: align versions, avoid duplicate wgpu/winit, restrict optional features such as clipboard/links if unwanted.
- Each crate: exact license file, MSRV, feature graph, security advisories, transitive/native dependencies and target OS.
