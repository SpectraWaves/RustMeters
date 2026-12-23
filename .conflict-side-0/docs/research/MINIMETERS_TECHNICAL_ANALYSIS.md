# MiniMeters — public technical analysis
**Research snapshot:** 20 December 2026; no internal source code was accessed.

## Published facts
The Windows/macOS/Linux distribution lists SDL. Changelog 1.0 (1 August 2025) describes spectrum, spectrogram, waveform, stereo, scope, loudness, and VU; CLAP/VST3/AU plugin support, presets, and color maps. Spectrum offers FFT sizes 1024–16384, spectrogram offers 1024–8192. SIMD AVX2, SSE2, and NEON are reported for spectrum and spectrogram. This does not prove identical internal algorithms or RustFFT instruction sets.

| Capability | Technique for an independent product (proposal) |
|---|---|
| Spectrum | Window + real FFT + calibrated dB + frequency mapper |
| Spectrogram | STFT + circular texture + LUT |
| Waveform | Min/max decimation, filter bank |
| Stereo | Phase correlation, M/S, XY |
| Scope | Trigger hysteresis, holdoff |
| Loudness | ITU BS.1770 / EBU R128 |
| VU | Rectification, calibrated ballistics |

No conclusions are drawn about per-platform GPU APIs, threading, overlap, window, smoothing, or internal memory layout without a specific official source. OpenGL is not the only option. No identical layout, name, artwork, shader, or proprietary source code is copied.
## Research actions
- Abstract user-facing features into requirements and synthetic fixtures.
- Compare concepts from open-source projects, rather than extracting a proprietary binary.
- Test this product's own correctness and performance; do not claim it is faster without an equivalent benchmark.

## Sources
- https://minimeters.app/
- https://minimeters.app/changelog/1.0.0/
- https://directmusic.itch.io/minimeters
- https://directmusic.itch.io/minimeters/devlog/999502/minimeters-v10-a-new-minimeters
