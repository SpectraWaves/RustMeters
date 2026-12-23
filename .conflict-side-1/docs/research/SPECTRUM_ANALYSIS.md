# Spectrum module
Audio → window → FFT → calibrated bins → raw metric → smoothing/peak → mapping → GPU. Snapshot includes epoch, sample index, Fs, N, H, mode, unit, validity/gap. GUI is presentation, not measurement.
- Linear x=(f-fmin)/(fmax-fmin); log x=ln(f/fmin)/ln(fmax/fmin), fmin>0; fmax≤Nyquist. DC excluded log. Optional Mel m=2595 log10(1+f/700).
- Cache mapping per Fs/N/scale/width. Many bins per pixel: max amplitude for peak display; energy aggregation has separate units. Interpolation display is not added resolution.
- Default Mid stereo, log 20Hz–20kHz constrained by Nyquist; L/R/M/S selectable. Raw dBFS and smoothed dBFS labeled; peak hold, range, optional cosmetic slope dB/oct with separate raw readout.
- Optional peak estimator: quadratic fit on 3 log magnitudes around isolated interior max, clamp and reject quiet/invalid cases.
## Acceptance
Bin-centered sine ±0.2dB; equal octaves equal x; labels adapt sample rate. Smoothing timing consistent at 60/120fps, silence no NaN, DC/Nyquist correct. Two-tone resolution depends on window; no false separation. Freeze visual only, raw analysis continues when configured.
## Sources
[FFT/STFT](FFT_AND_STFT.md), [DSP](DSP_ALGORITHMS.md), https://docs.rs/realfft/3.5.1/realfft/
