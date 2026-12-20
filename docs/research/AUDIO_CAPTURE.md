# Audio capture
WASAPI shared-mode loopback on render endpoint captures system mix; Microsoft documents event-driven loopback on Windows 10 1703+. Exclusive routing/protected content may not be available. wasapi 0.28.0 documents event buffering, device notifications and loopback. CPAL input for microphones/interfaces, query supported formats. CPAL not assumed sufficient for system loopback.
| Platform | Candidate | Status |
|---|---|---|
| Windows x64 | wasapi + CPAL | MVP planned |
| Linux | PipeWire monitor/source, CPAL | feasibility later |
| macOS | Core Audio taps, CPAL | verify OS/entitlement/permission |
| DAW | separate plugin/IPC | future spike |
## Contract
PCM f32 interleaved complete frames, actual sample rate, layout, monotonic sample index/epoch, OS timestamp when available, gap flag. Convert native sample format, sanitize nonfinite; no clipping valid >1 values. Mono/stereo only; reject unsupported channels with error. One source active; no mixed clocks/resampling MVP.
## Tests
44.1/48/96k if supported, variable packets, silence flags, disconnect/default change, sleep/resume, stop, queue overflow, format changes. Deterministic fake source for correctness. No persistent audio storage/network by default. Callback counters only, no per-sample logging.
## Sources
https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording
https://docs.rs/wasapi/0.28.0/wasapi/
https://docs.rs/cpal/latest/cpal/traits/trait.DeviceTrait.html
