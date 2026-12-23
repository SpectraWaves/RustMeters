# FFT and STFT
DFT X[k]=sum x[n]w[n]exp(-j2πkn/N); even N real FFT keeps k=0..N/2. Frequency k Fs/N; Δf=Fs/N is bin spacing, not guaranteed separation. Window duration N/Fs; hop H/Fs. Default periodic Hann w[n]=0.5-0.5cos(2πn/N), optional Blackman-Harris.
| Fs | N | H (75% overlap) | Bin spacing | Window | Updates/s |
|---|---:|---:|---:|---:|---:|
| 48000 | 1024 | 256 | 46.875 Hz | 21.33 ms | 187.5 |
| 48000 | 4096 | 1024 | 11.71875 Hz | 85.33 ms | 46.875 |
| 48000 | 8192 | 2048 | 5.859375 Hz | 170.67 ms | 23.4375 |
| 48000 | 16384 | 4096 | 2.9296875 Hz | 341.33 ms | 11.71875 |
Zero padding does not add physical resolution. Larger N trades temporal for spectral detail.
## Implementation
RealFftPlanner<f32>, plan_fft_forward, make_input_vec/output_vec/scratch_vec at config time, process_with_scratch per hop (input overwritten). Refill from independent history. Cache keyed by epoch, channel mode, N, H, window, alignment. Reuse only when compatible. M/S can be derived from matching complex L/R transforms, not from magnitudes alone.
## Calibration
Bin-centered peak amplitude = 2|X[k]|/sum(w) for interior bins; DC and even-N Nyquist are not doubled. dBFS=20log10(max(A,epsilon)). PSD = |X|²/(Fs sum(w²)), double one-sided interior; units FS²/Hz, different from dBFS amplitude. Coherent gain correction does not remove off-bin leakage.
## Validation
Fs 48k/N4096 k85 → 996.09375 Hz, sine amplitude 0.5 → -6.0206 dBFS ±0.2. DC 0.5 and alternating ±0.5 Nyquist are the same. Compare against a tiny DFT, chirp, seeded random, silence, fractional offsets. Full window first, center timestamp, reset/refill on gap. No allocations in steady processing.
## Sources
https://docs.rs/realfft/3.5.1/realfft/
https://docs.rs/realfft/latest/realfft/trait.RealToComplex.html
https://docs.rs/rustfft/6.4.1/rustfft/
