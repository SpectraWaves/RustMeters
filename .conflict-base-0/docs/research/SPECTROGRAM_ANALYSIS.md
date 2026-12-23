# Spectrogram module
Reuse STFT when config matches spectrum. One ordered column per hop via bounded queue (not latest-only); sequence gaps explicit. Ring texture stores scalar magnitude dB. GPU read head uniform maps time modulo capacity; upload only new columns. LUT changes recolor existing values without FFT.
## Budget
48k/N4096/H1024 =46.875 columns/s. 10s needs ceil(468.75)=469 columns, allocate 512. 2049 bins ×512×2 bytes ≈2.00 MiB R16Float excluding staging/driver. Verify format filterability/support; fallback R32Float or quantized R8 based on error budget, row alignment/device limits. 30s optional constrained by memory.
## Design
Time horizontal, frequency vertical, oldest→newest, gap markers; log/linear scale and explicit unit. Keep raw bins, shader samples mapped frequency. Freeze behavior explicit. Hidden suspend presentation and history by default; restore clears/marks gap. Multi-resolution/CQT research later; not a claim of MiniMeters internal algorithm.
## Acceptance
Tone horizontal trace, ascending chirp upward, impulse aligned to hop, wrap continuous, LUT without recompute, sample-rate/epoch change resets history. Resize preserves time. Overload marks gap, queue remains bounded.
Sources: [FFT/STFT](FFT_AND_STFT.md), https://docs.rs/wgpu/30.0.0/wgpu/, https://www.w3.org/TR/WGSL/
