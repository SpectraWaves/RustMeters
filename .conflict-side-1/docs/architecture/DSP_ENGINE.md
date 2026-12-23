# DSP engine architecture
DSP is platform-independent, no window/graphics/capture backend dependency. dsp-core low-level math, analysis-engine scheduling and meters. Audio sample time drives processing.
## Data ownership
Worker owns PCM circular history, FFT planner/input/output/scratch buffers, window cache, filters, analysis state. Input length N, H sample hop counts; process all complete hops until budget, drop stale backlog only on explicit policy/gap. No allocation on steady hot path. Config updates validated/control queue; build new plans before swap at epoch or frame boundary. Share only compatible FFT frames by key (epoch, Fs, channel mode, N, H, window, alignment).
## Interfaces (design)
- AnalysisConfig: fft_size, hop_size, window, source_epoch, channel mode, enabled meters.
- AnalysisFrame: header (center sample, sequence, Fs, N, validity, units), fixed-capacity spectrum values, waveform envelope, meter summaries as enabled.
- Spectrum/latest: preallocated triple or double buffer with ownership handoff; reader never sees mutable writer memory; drop visual snapshot if reader lags.
- Spectrogram/ordered: bounded SPSC columns with timestamps and gaps; not latest-only.
- Control: reset, source change, config, visibility demand; never blocks capture.
Double/triple buffer synchronization to be implemented and reviewed; use bounded crate/pool if feasible rather than bespoke unsafe.
## Processing
1. Drain validated PCM frames, convert L/R to configured mode, append to history.
2. On full window/hop schedule RealFFT with preallocated scratch, normalize with coherent gain.
3. Raw calibrated data, optional display smoothing; decimation/envelope from original PCM.
4. Extended meters independent cadence: loudness library receives every contiguous frame when active; gap/reset documented; never feed smoothed spectrum as loudness.
5. Publish latest data and chronological columns. On backlog record gaps and reset when required.
## Tests
Math fixtures use f64 reference when applicable. Compare sample index/cadence, no NaN, taper, DC/Nyquist, phase and filter response. NFR-01/05/06; count allocations and p99 hop time. Visibility disables unnecessary DSP when no consumer remains; on reenable reset or mark gaps. See [FFT](../research/FFT_AND_STFT.md) and [CPU benchmark](../benchmarks/CPU_BENCHMARK.md).
