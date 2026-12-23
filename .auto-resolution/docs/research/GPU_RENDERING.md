# GPU rendering
Choose wgpu native/WGSL + winit + egui; one event loop/device. wgpu 30.0.0 includes DX12, Vulkan, Metal and GLES feature backends. Windows MVP DX12 first, Vulkan alternative after spike. Not a custom driver; no browser runtime.
| Module | Data | Render |
|---|---|---|
| Spectrum | x map + dB bins | AA strip/filled mesh |
| Spectrogram | scalar ring texture + LUT | shader samples mapped freq |
| Waveform | min/max envelope | instanced vertical spans |
| Stereo | XY points | optional persistent target |
| Scope | triggered samples | AA polyline |
Cache static geometry and pipelines; persistent buffers, batched uploads, no blocking readback. WGSL POD alignment, texture formats/limits and linear/sRGB conversions checked. CPU FFT baseline; GPU FFT only after measurable gain.
## Scheduling and recovery
Live 60fps via WaitUntil/deadline; static Wait, hidden/minimized suspend redraw; no busy Poll. Window zero size skip, surface out-of-date/lost reconfigure, timeout backoff, OOM graceful. Device loss distinct reinit. GPU never owns audio state mutex.
## Validation
Profile CPU submit/present separately from GPU timestamps (feature-dependent). Test iGPU/dGPU, DPI, resize, hidden, format fallback, texture wrap/VRAM. See [GPU benchmark](../benchmarks/GPU_BENCHMARK.md).
Sources: https://docs.rs/crate/wgpu/30.0.0/source/Cargo.toml.orig ; https://docs.rs/crate/egui-wgpu/0.38.1 ; https://docs.rs/winit/ ; https://www.w3.org/TR/WGSL/
