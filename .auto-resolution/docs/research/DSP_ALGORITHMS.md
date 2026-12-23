# DSP algorithms and units
Convention: f32 PCM nominal full scale ±1; sanitize nonfinite values, do not clip valid samples >1. Use f64 accumulation when needed.
| Function | Method | Output |
|---|---|---|
| Peak | max(abs(x)) | 20 log10(max(p,epsilon)) dBFS |
| RMS | sqrt(sum(x²)/N) | RMS dBFS, not peak |
| Mid/Side | M=(L+R)/2, S=(L-R)/2 | Explicit convention, cancellation possible |
| Correlation | sum(LR)/sqrt(sum(L²)sum(R²)) | [-1,1], undefined if energy is zero |
| Waveform | min/max sample per pixel time bucket | Preserve impulses |
| Multiband | IIR crossover, optional FIR | Measure phase and response |
| Scope | hysteresis zero-crossing + holdoff | Triggered window |
| Loudness | ebur128 | LUFS M/S/I + true peak, LRA |
| VU | rectification, averaging, calibration | Meter ballistics; separate from LUFS |
## Smoothing
a=exp(-dt/tau), y=a*y_prev+(1-a)*target; distinct attack/release. dt follows the analysis timestamp, not FPS. Average linear power first when measuring energy; dB smoothing is display-only. Keep the raw meter and the display floor separate.
## Filtering
Biquad DF2T for static filters, DF1 as a retune candidate; coefficients at the actual Fs and cutoff < Nyquist. State per channel, no reset per frame. Validate impulse/frequency response and summed bands; do not assume perfect reconstruction.
## Loudness
ebur128 documents M/S/I, true peak, and LRA. Targets: EBU momentary 400 ms, short-term 3 s, integrated gated/reset; EBU test set, no compliance claim yet. VU calibration and step response must be specified separately.
## Fixtures
Amplitude 0.5 sine: peak -6.0206 dBFS, RMS -9.0309 dBFS integer cycles. In-phase +1, anti-phase -1 corr; silent undefined. DC, impulse, crossover sweep, step smoothing/rate change. ±0.2 dB controlled peak/RMS target.
## Sources
https://docs.rs/biquad/0.6.0/biquad/
https://docs.rs/crate/ebur128/0.1.11
https://www.itu.int/rec/R-REC-BS.1770/en
https://tech.ebu.ch/loudness/
