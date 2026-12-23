# Open technical references
Read the API documentation, public source, examples, issues, benchmarks, and license at the selected tag. No third-party source is bundled.
| Project | Focus |
|---|---|
| [RustFFT](https://github.com/ejmahler/RustFFT) | FFT planner, SIMD |
| [RealFFT](https://github.com/HEnquist/realfft) | Real signal, preallocation |
| [CPAL](https://github.com/RustAudio/cpal) | Input/callback negotiation |
| [wasapi-rs](https://github.com/HEnquist/wasapi-rs) | Windows loopback |
| [rtrb](https://github.com/mgeier/rtrb) | Bounded SPSC |
| [wgpu](https://github.com/gfx-rs/wgpu) | GPU backend/example |
| [egui](https://github.com/emilk/egui) | Native UI integration |
| [CAVA](https://github.com/karlstav/cava) | Spectrum & band mapping study |
| [Sonic Visualiser](https://github.com/sonic-visualiser/sonic-visualiser) | Spectral analysis; GPL v2+ per repo, reference-only |
| [Spek](https://github.com/alexkay/spek) | Offline spectrogram; reference-only |
| [LSP Plugins](https://github.com/lsp-plugins) | Meter/plugin study; reference-only |
## Literature/standards
- [Spectral Audio Signal Processing](https://ccrma.stanford.edu/~jos/sasp/) — Julius O. Smith, FFT/STFT/windows (automatic access blocked; manual reading).
- [DSP Guide](https://www.dspguide.com/) — DSP fundamentals, filters (further reading).
- [WGSL specification](https://www.w3.org/TR/WGSL/) — shader.
- [Learn WGPU](https://sotrh.github.io/learn-wgpu/) — tutorial, match the API version.
- [ITU BS.1770](https://www.itu.int/rec/R-REC-BS.1770/en) and [EBU test set](https://tech.ebu.ch/loudness/).
- [Microsoft loopback recording](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording).
## Intake checklist
1. Pin the tag and the docs.rs/crate/name/version URL.
2. Read Cargo.toml, MSRV, features, license, safety, and error paths.
3. Create an isolated smoke test; measure allocations and CPU/GPU.
4. Record ADRs and test results; audit licenses before adapting code.
