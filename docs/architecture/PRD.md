# Product Requirements Document — Rust Native Audio Meter

**Version:** 0.1.0 | **Date:** 20 December 2026 | **Status:** Draft engineering
**Codename:** Rust Audio Meter (temporary) | **Initial target:** Windows x86_64

## 1. Product vision
Native desktop application for real-time monitoring of audio from system output or an audio interface. Uses Rust libraries to reduce development time without giving up control over DSP and GPU. MiniMeters is a reference for the category and public capabilities; this product uses an independent engine, UI design, code, and assets.

Primary users: producers, sound designers, mixing/mastering engineers, and streamers. Goals: calibrated spectrum, responsive spectrogram and waveform, low idle CPU usage, device recovery, and a modular architecture. Native executable with no Electron, WebView, or browser runtime. Not an audio editor; it does not modify the played signal.

## 2. Functional requirements
| ID | Requirement | Priority / phase | Acceptance criteria |
|---|---|---|---|
| FR-01 | System output (WASAPI loopback), CPAL input, source selector | P0/M1 | Mono/stereo 44.1/48/96 kHz at supported formats; switch source without restart |
| FR-02 | PCM f32, sample index, source epoch | P0/M1 | Whole frames, detected gaps, validated format/channels |
| FR-03 | Real-time spectrum, FFT 1024–16384, L/R/M/S | P0/M2 | Bin-centered sine 0.5 peak = -6.0206 dBFS ±0.2 dB; correct Hz labels |
| FR-04 | Log/linear mapping, smoothing, peak hold | P0/M2 | Raw data remains available; smoothing independent of FPS |
| FR-05 | Spectrogram with history, colormap, and frequency/time axes | P0/M3 | Correct ring texture wrap, marked gaps, LUT swap without re-running FFT |
| FR-06 | Full-band waveform and envelope | P0/M3 | Single-sample impulse visible with min-max decimation |
| FR-07 | Original layout, resize, pin-on-top if available, presets | P0/M3 | Validated saved settings; basic keyboard controls |
| FR-08 | Device change/disconnect, silence, GPU loss | P0/M3 | Recovery or error status; capture never blocks |
| FR-09 | Diagnostics: FPS, audio gaps, DSP timings, queue depth | P0/M3 | Accurate counters, no logging in the callback |
| FR-10 | Multiband waveform, stereometer, triggered scope | P1/M4 | Filter tests, stereo phase, trigger/hysteresis |
| FR-11 | RMS, peak, LUFS M/S/I, true peak, VU | P1/M4 | Clear units, EBU test set, calibration and reset |
| FR-12 | CLAP/VST3/AU plugin/bridge, optional audio recording | P2/M5 | Feasibility + license review before implementation |

MVP non-goals: DAW plugin, recording, surround, cloud/AI, GPU FFT, exact copy of an interface or proprietary algorithms. Linux/macOS after the Windows MVP; no support claimed before physical device testing.

## 3. User workflow
1. Open the app, select system output or a device input. Access local audio explicitly; no recording/network by default.
2. The three MVP meters (Spectrum, Spectrogram, Waveform) receive the same audio source and show a status when a device is unavailable.
3. The user adjusts FFT, scale, smoothing, duration, display gain/range; visual changes do not modify the signal.
4. Resize or minimize; gaps and device recovery are visible. Save a preset, stop capture when done.
5. Exit: stop the stream, shut down/join DSP, release the GPU, and save configuration atomically.

## 4. Architecture and technology
    WASAPI / CPAL backend
       -> bounded SPSC (rtrb)
       -> DSP worker (RealFFT + RustFFT SIMD)
       -> latest spectrum / ordered STFT columns / waveform envelope
       -> renderer (wgpu + WGSL)
       -> winit native window + egui settings

- CPU does FFT, DSP, and calibrated metrics; GPU draws. GPU FFT only if benchmarks show a benefit.
- RealFFT relies on RustFFT; do not declare rustfft directly unless a complex FFT API is needed.
- Platform backends are separated with cfg. Use sample index/epoch as the time base, not FPS.
- Wgpu/egui-wgpu/egui-winit/winit are pinned as one compatibility set; one device/surface and event loop.
- Crates used for the MVP: wasapi, cpal, rtrb, realfft, wgpu, winit, egui, egui-wgpu, egui-winit, bytemuck, serde, toml, tracing. Biquad and ebur128 at the advanced-meter milestone; optional deps deferred.
- Workspace plan: [ROOT_DIR.md](ROOT_DIR.md). Details: [Audio](AUDIO_ENGINE.md), [DSP](DSP_ENGINE.md), [Renderer](RENDER_ENGINE.md).

## 5. Non-functional requirements (targets, not yet measured)
| ID | Initial target | Condition |
|---|---|---|
| NFR-01 | 0 heap allocation / blocking mutex / file I/O / logging on the callback hot path | instrumentation, code review |
| NFR-02 | Idle CPU median ≤1%, p95 ≤3% of one logical core | idle 60 s, capture off, window still |
| NFR-03 | Active CPU median ≤15% of one logical core (stretch) | 48 kHz stereo, N4096/H1024, 3 meters, 60 FPS, 1280×720 |
| NFR-04 | CPU frame p95 ≤16.7 ms and GPU pass p95 ≤8 ms | 60 Hz display, timestamps if supported |
| NFR-05 | DSP p99 <50% of hop duration | 48k H1024: <10.67 ms |
| NFR-06 | 0 dropped audio frames in a nominal 10-minute run | compare counts; overload gaps marked |
| NFR-07 | Steady RSS ≤200 MiB; GPU history ≤32 MiB | no unbounded growth, 60-minute soak |
| NFR-08 | End-to-end p95 ≤120 ms | N4096/H1024, 48k, pulse test; report window delay/hop/present separately |
| NFR-09 | Offline-first, no persistent PCM by default | no runtime network dependency |
| NFR-10 | Reproducible build | lockfile, pinned toolchain, CI/test/license gate |

Record hardware/driver/OS, power plan, display refresh, active modules, sample rate, and buffer. Core-normalized CPU = 100 × process CPU time / wall time; not the same as whole-system percentage. Targets may be revised after a pilot baseline; they are not MiniMeters benchmark results.

## 6. Roadmap and definition of done
| Milestone | Deliverable | Gate |
|---|---|---|
| M0 | Dependency and toolchain spike, native window, audio enumeration, FFT smoke | cargo check/test on Windows target; graph audit |
| M1 | Capture loopback/input, SPSC, fake source | format conversion, overflow, device error |
| M2 | FFT/STFT + spectrum calibration | sine, DC, Nyquist, noise fixtures pass |
| M3 | GPU spectrum, spectrogram, waveform, presets/diagnostics | correctness, latency, idle, 60 min soak, basic package |
| M4 | Extended meters and filters | stereo/trigger, filter sweep, EBU tests |
| M5 | Cross-platform + plugin/R&D | platform test matrix, SDK licensing, protocol design |

Development estimates after M0; no release dates are invented.

## 7. Test and release gating
- Unit: bin-centered/off-bin, silence, DC, Nyquist, impulse, seeded noise, two-tone, correlation, sample-rate switch, window compensation.
- Integration: deterministic fake capture, full/empty queue, discontinuity, source epoch reset, GPU resize/high-DPI/minimize, renderer recovery.
- Visual: history wrap, colormap, scales, units, clipping indication; keyboard and resize.
- Performance: [CPU benchmark](../benchmarks/CPU_BENCHMARK.md) and [GPU benchmark](../benchmarks/GPU_BENCHMARK.md). Results are pending.
- Stop release on crash, NaN, mislabeled data, callback blocking, unbounded queue, failed device recovery, or unresolved licensing.

## 8. Risks and open decisions
| Risk | Mitigation |
|---|---|
| Shared loopback does not cover all sources | Test routing, exclusive-mode limitation; alternative input |
| High idle CPU | event-driven/paced waits, suspend hidden work, telemetry |
| Bass resolution | larger FFT size or multiresolution R&D; zero padding is not physical resolution |
| Driver/backend incompatibility | detect GPU features, test DX12/Vulkan, graceful recovery |
| Dependency mismatch | verify Cargo graph at M0, pin the release family |
| IP/license | independent design, SPDX, full dependency-tree review |
| Peak lag | dt-based display smoothing, independent raw values |

Not yet decided: product name, project license, minimum OS target, reference hardware, packaging, and plugin strategy. Windows-first, default 4096/1024, 60 FPS, and the three MVP meters are temporary design decisions.

## 9. Document index
- [MiniMeters technical analysis](../research/MINIMETERS_TECHNICAL_ANALYSIS.md)
- [Open source references](../research/OPEN_SOURCE_REFERENCES.md)
- [DSP algorithms](../research/DSP_ALGORITHMS.md)
- [FFT/STFT](../research/FFT_AND_STFT.md)
- [Spectrum](../research/SPECTRUM_ANALYSIS.md)
- [Spectrogram](../research/SPECTROGRAM_ANALYSIS.md)
- [SIMD](../research/SIMD_OPTIMIZATION.md)
- [GPU rendering](../research/GPU_RENDERING.md)
- [Audio capture](../research/AUDIO_CAPTURE.md)
- [Library catalog](../dependencies/LIBRARY_CATALOG.md)
- [Compatibility](../dependencies/COMPATIBILITY_MATRIX.md)
- [License audit](../dependencies/LICENSE_AUDIT.md)
- [Audio engine](AUDIO_ENGINE.md)
- [DSP engine](DSP_ENGINE.md)
- [Render engine](RENDER_ENGINE.md)
- [CPU benchmark](../benchmarks/CPU_BENCHMARK.md)
- [GPU benchmark](../benchmarks/GPU_BENCHMARK.md)

Public sources and version-specific documentation are in the linked documents; no compile, full transitive-graph audit, or hardware benchmark has been performed for this draft.
