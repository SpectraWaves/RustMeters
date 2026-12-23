# Audio engine architecture
## Boundaries
audio-core (PCM schema) <- audio-capture (backend adapter) -> SPSC queue -> DSP worker. No GUI/GPU dependency in audio-core/capture. One active capture endpoint. Control commands run outside RT.
| Owner | Responsibility |
|---|---|
| Supervisor/control | device enumeration, format negotiation, start/stop, epoch, recovery |
| Backend capture thread/callback | copy/convert to preallocated framed buffer, sequence, counters |
| DSP worker | drain queue, continuity validation, processing, snapshots |
| UI | source selection and status, no ownership of audio callback |
## Contracts (conceptual)
AudioPacket metadata: epoch:u64, sample_start:u64 (frames), frames:u32, sample_rate:u32, channels:u8, timestamp optional monotonic, flags (silence,gap). PCM payload fixed pool/block or fixed-size frame ring; variable packet split without partial frames. Actual device channel mapping validated. Use rtrb SPSC with primitive/Copy slots, bounded capacity proposed 8192 frames (~170.7ms at 48k); adjust via benchmark. Producer full: never wait/overwrite consumer-owned slot; drop whole packet/frames with atomic counter and advance source sequence. Consumer detects missing sequence and resets analysis histories if discontinuity. Empty: no fake samples; explicit stale/silence semantics. Zero fill only when OS marks capture packet silent.
## Lifecycle
Stopped -> Starting -> Running -> Reconfiguring/Recovering -> Running or Error -> Stopped. Each reconfiguration creates epoch; stop old stream/join producer before releasing queue; new epoch reset DSP and render histories. Retry bounded exponential backoff, explicit user error/status. Distinguish device actual silence from no packets. Avoid RT allocation, lock, log, file IO, arbitrary waits.
## Worker wakeup
WASAPI event-driven packet read; CPAL callback bounded push. DSP worker paced blocking wait or control-side notification architecture validated for RT safety; no busy-spin, no lock-taking notifier in callback. Set timeout by buffer budget/hop, measure wake jitter and overflow. Non-RT control separate channel. Shutdown signal wakes/joins worker.
## APIs (design)
- CaptureBackend: enumerate(), open(config), start(), stop(), status(); actual config returned.
- AudioSink: try_push_frames(meta,data) nonblocking; returns accepted/dropped.
- CaptureMetrics: attempted, accepted, dropped, gap, callback duration (instrumented), errors.
## Tests
Fake source can schedule deterministic packet sizes and gaps. Test wrap, full/drop, format conversion, sequence wrap handling, mono, sample rate change, device unplug and shutdown, recovery during resize. Verify all allocation before stream starts. See [capture research](../research/AUDIO_CAPTURE.md).
