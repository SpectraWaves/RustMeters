# Root directory — Cargo workspace layout

**Status:** repository layout. `PRD.md` and this file live in `docs/architecture/`, not in the root directory.

## Root tree

```text
minimeters-opensource/
├── README.md
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── rustfmt.toml
├── deny.toml
├── .gitignore
├── .cargo/
│   └── config.toml
├── .github/
│   └── workflows/
│       ├── ci.yml
│       ├── dependency-audit.yml
│       └── release.yml
├── docs/
│   ├── research/
│   │   ├── MINIMETERS_TECHNICAL_ANALYSIS.md
│   │   ├── OPEN_SOURCE_REFERENCES.md
│   │   ├── DSP_ALGORITHMS.md
│   │   ├── FFT_AND_STFT.md
│   │   ├── SPECTRUM_ANALYSIS.md
│   │   ├── SPECTROGRAM_ANALYSIS.md
│   │   ├── SIMD_OPTIMIZATION.md
│   │   ├── GPU_RENDERING.md
│   │   └── AUDIO_CAPTURE.md
│   ├── dependencies/
│   │   ├── LIBRARY_CATALOG.md
│   │   ├── COMPATIBILITY_MATRIX.md
│   │   └── LICENSE_AUDIT.md
│   ├── architecture/
│   │   ├── PRD.md
│   │   ├── ROOT_DIR.md
│   │   ├── AUDIO_ENGINE.md
│   │   ├── DSP_ENGINE.md
│   │   └── RENDER_ENGINE.md
│   └── benchmarks/
│       ├── CPU_BENCHMARK.md
│       └── GPU_BENCHMARK.md
├── apps/
│   └── desktop/
│       ├── Cargo.toml
│       ├── src/
│       │   ├── main.rs
│       │   ├── app.rs
│       │   ├── lifecycle.rs
│       │   ├── event_loop.rs
│       │   └── diagnostics.rs
│       └── tests/
│           └── smoke.rs
├── crates/
│   ├── audio-core/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── format.rs
│   │       ├── frame.rs
│   │       ├── timestamp.rs
│   │       └── error.rs
│   ├── audio-capture/
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── backend.rs
│   │   │   ├── device.rs
│   │   │   ├── supervisor.rs
│   │   │   ├── transport.rs
│   │   │   ├── conversion.rs
│   │   │   ├── metrics.rs
│   │   │   ├── cpal_input.rs
│   │   │   ├── windows/
│   │   │   │   ├── mod.rs
│   │   │   │   └── wasapi_loopback.rs
│   │   │   ├── linux/                    # future
│   │   │   │   ├── mod.rs
│   │   │   │   └── pipewire_capture.rs
│   │   │   └── macos/                    # future
│   │   │       ├── mod.rs
│   │   │       └── coreaudio_tap.rs
│   │   └── tests/
│   │       ├── transport.rs
│   │       └── simulated_capture.rs
│   ├── dsp-core/
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── fft.rs
│   │   │   ├── stft.rs
│   │   │   ├── window.rs
│   │   │   ├── calibration.rs
│   │   │   ├── magnitude.rs
│   │   │   ├── frequency.rs
│   │   │   ├── smoothing.rs
│   │   │   ├── decimation.rs
│   │   │   ├── filters.rs               # M4
│   │   │   └── simd.rs                  # optimization only if needed
│   │   ├── benches/
│   │   │   ├── fft.rs
│   │   │   └── kernels.rs
│   │   └── tests/
│   │       ├── fft_calibration.rs
│   │       ├── smoothing.rs
│   │       └── filter_response.rs
│   ├── analysis-engine/
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── config.rs
│   │   │   ├── scheduler.rs
│   │   │   ├── worker.rs
│   │   │   ├── history.rs
│   │   │   ├── snapshot.rs
│   │   │   ├── transport.rs
│   │   │   └── meters/
│   │   │       ├── mod.rs
│   │   │       ├── spectrum.rs
│   │   │       ├── spectrogram.rs
│   │   │       ├── waveform.rs
│   │   │       ├── multiband.rs         # M4
│   │   │       ├── stereometer.rs       # M4
│   │   │       ├── oscilloscope.rs      # M4
│   │   │       ├── loudness.rs          # M4
│   │   │       └── vu.rs                # M4
│   │   └── tests/
│   │       ├── analysis_pipeline.rs
│   │       └── gap_recovery.rs
│   ├── render-engine/
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── backend.rs
│   │   │   ├── surface.rs
│   │   │   ├── resources.rs
│   │   │   ├── frame_scheduler.rs
│   │   │   ├── grid.rs
│   │   │   ├── colormap.rs
│   │   │   └── meters/
│   │   │       ├── mod.rs
│   │   │       ├── spectrum.rs
│   │   │       ├── spectrogram.rs
│   │   │       ├── waveform.rs
│   │   │       ├── stereometer.rs       # M4
│   │   │       ├── oscilloscope.rs      # M4
│   │   │       └── level_meter.rs       # M4
│   │   ├── shaders/
│   │   │   ├── spectrum.wgsl
│   │   │   ├── spectrogram.wgsl
│   │   │   ├── waveform.wgsl
│   │   │   ├── grid.wgsl
│   │   │   └── vectorscope.wgsl         # M4
│   │   └── tests/
│   │       └── resource_layout.rs
│   ├── ui-framework/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── theme.rs
│   │       ├── layout.rs
│   │       ├── settings.rs
│   │       ├── source_picker.rs
│   │       └── preset_panel.rs
│   ├── app-config/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── schema.rs
│   │       ├── validate.rs
│   │       └── storage.rs
│   ├── audio-ipc/                       # M5 optional
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── protocol.rs
│   │       └── transport.rs
│   └── plugin-bridge/                   # M5 optional
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           └── bridge.rs
├── config/
│   ├── default.toml
│   └── presets/
│       └── default.toml
├── assets/
│   ├── icons/
│   ├── fonts/
│   └── colormaps/
├── tests/
│   ├── fixtures/                        # synthetic signal recipes
│   ├── integration/
│   └── golden/
├── benchmarks/
│   ├── scenarios/
│   ├── results/
│   └── scripts/
├── scripts/
│   ├── build.ps1
│   ├── test.ps1
│   └── benchmark.ps1
├── packaging/
│   ├── windows/
│   ├── linux/                           # future
│   └── macos/                           # future
└── THIRD_PARTY_NOTICES.md
```

## Ownership and dependency direction
| Package | Depends on | Responsibility |
|---|---|---|
| audio-core | std, typed error helper | format/frame/timestamp types only |
| audio-capture | audio-core, rtrb, cpal, wasapi (Windows) | source adapters and bounded transport |
| dsp-core | realfft, optional biquad | pure DSP; deterministic math |
| analysis-engine | audio-core, dsp-core, rtrb, optional ebur128 | scheduler, meters, shared snapshots |
| render-engine | analysis-engine public frame types, wgpu, bytemuck | GPU resources and custom meters |
| ui-framework | egui, egui-winit, app-config | UI settings, source picker, layout |
| app-config | serde, toml | schema, validation, atomic persistence |
| desktop | all MVP crates, winit, egui-wgpu | composition root, event loop, lifecycle |
| audio-ipc / plugin-bridge | audio-core, protocol candidates | optional M5, independent |

No dependency from audio or DSP back to desktop/render/UI. Analysis frame APIs may move into separate small crate if coupling grows. Windows-only dependency behind platform cfg. Root integration tests need an actual workspace member or app tests harness; proposed tests/ directory stores fixtures/golden and future harness, not automatically discovered by virtual workspace.

## Actual contents
The workspace in `apps/` and `crates/`, `Cargo.toml`/`Cargo.lock`, shaders, and build scripts now exist. Compatibility commands are in [COMPATIBILITY_MATRIX](../dependencies/COMPATIBILITY_MATRIX.md).
