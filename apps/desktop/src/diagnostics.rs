use crate::gpu::Timing;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Samples {
    data: Vec<f32>,
    cursor: usize,
}

impl Samples {
    fn push(&mut self, value: f32) {
        // A 60s window at the largest supported refresh target.
        if self.data.len() < 7200 {
            self.data.push(value);
        } else {
            self.data[self.cursor] = value;
        }
        self.cursor = (self.cursor + 1) % 7200;
    }
    fn p95(&self) -> Option<f32> {
        let mut copy = self.data.clone();
        if copy.is_empty() {
            return None;
        }
        let i = (95 * copy.len()).div_ceil(100) - 1;
        Some(*copy.select_nth_unstable_by(i, f32::total_cmp).1)
    }
    fn display(&self) -> String {
        self.p95()
            .map_or_else(|| "n/a".into(), |n| format!("{n:.3}"))
    }
}

pub struct Diagnostics {
    since: Instant,
    last: Instant,
    draws: u64,
    frames: u64,
    cpu: Samples,
    gpu: Samples,
    submit: Samples,
    present: Samples,
    interval: Samples,
    pub fps: f32,
}

impl Default for Diagnostics {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            since: now,
            last: now,
            draws: 0,
            frames: 0,
            cpu: Samples::default(),
            gpu: Samples::default(),
            submit: Samples::default(),
            present: Samples::default(),
            interval: Samples::default(),
            fps: 0.,
        }
    }
}

impl Diagnostics {
    pub fn frame(&mut self, duration: Duration, timing: Timing) {
        let now = Instant::now();
        self.cpu.push(duration.as_secs_f32() * 1000.);
        if let Some(t) = timing.gpu_ms {
            self.gpu.push(t);
        }
        self.submit.push(timing.submit.as_secs_f32() * 1000.);
        self.present.push(timing.present.as_secs_f32() * 1000.);
        if self.draws > 0 {
            self.interval.push((now - self.last).as_secs_f32() * 1000.);
        }
        self.last = now;
        self.draws += 1;
        self.frames += 1;
        let seconds = (now - self.since).as_secs_f32();
        if seconds >= 1. {
            self.fps = self.frames as f32 / seconds;
            self.frames = 0;
            self.since = now;
        }
    }

    pub fn report(
        &self,
        adapter: &str,
        a: audio_capture::Metrics,
        d: analysis_engine::Metrics,
        r: render_engine::Stats,
    ) -> String {
        format!(
            "{adapter}
Frames {}    FPS {:.1}    interval p95 {} ms
CPU frame p95 {} ms    GPU pass p95 {} ms
Submit p95 {} ms    Present p95 {} ms
History {:.2} MiB    Upload {} bytes    Gaps {}
Audio {} attempted    {} accepted    {} dropped
PCM depth {} / {}    Source gaps {}    Errors {}
Callback max {}    Silent frames {}
DSP {} hops    {} µs last    {} µs p99
DSP gaps {}    Errors {}    Skipped snapshots {}
Dropped STFT columns {}",
            self.draws,
            self.fps,
            self.interval.display(),
            self.cpu.display(),
            self.gpu.display(),
            self.submit.display(),
            self.present.display(),
            r.history_bytes as f64 / 1048576.,
            r.uploaded_bytes,
            r.gaps,
            a.attempted,
            a.accepted,
            a.dropped,
            d.queue_depth,
            audio_capture::CAPACITY,
            a.gaps,
            a.errors,
            if a.max_callback_ns == 0 {
                "n/a".into()
            } else {
                format!("{} ns", a.max_callback_ns)
            },
            a.silent,
            d.hops,
            d.last_hop_us,
            d.p99_hop_us,
            d.gaps,
            d.errors,
            d.dropped_snapshots,
            d.dropped_columns
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearest_rank_and_bounded_window() {
        let mut values = Samples::default();
        assert_eq!(values.p95(), None);
        for i in 1..=100 {
            values.push(i as f32);
        }
        assert_eq!(values.p95(), Some(95.));
        for _ in 0..7200 {
            values.push(32.);
        }
        assert_eq!(values.p95(), Some(32.));
        assert_eq!(values.data.len(), 7200);
    }
}
