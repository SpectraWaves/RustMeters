use crate::{AnalysisConfig, Analyzer, Column, Snapshot, transport};
use audio_core::Frame;
use crossbeam_queue::ArrayQueue;
use rtrb::Consumer;
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, Default)]
pub struct Metrics {
    pub hops: u64,
    pub gaps: u64,
    pub dropped_columns: u64,
    pub dropped_snapshots: u64,
    pub last_hop_us: u64,
    pub p99_hop_us: u64,
    pub queue_depth: usize,
    pub errors: u64,
}

#[derive(Default)]
struct Counters {
    hops: AtomicU64,
    gaps: AtomicU64,
    dropped_columns: AtomicU64,
    dropped_snapshots: AtomicU64,
    last_hop_us: AtomicU64,
    p99_hop_us: AtomicU64,
    queue_depth: AtomicUsize,
    errors: AtomicU64,
}

impl Counters {
    fn read(&self) -> Metrics {
        Metrics {
            hops: self.hops.load(Relaxed),
            gaps: self.gaps.load(Relaxed),
            dropped_columns: self.dropped_columns.load(Relaxed),
            dropped_snapshots: self.dropped_snapshots.load(Relaxed),
            last_hop_us: self.last_hop_us.load(Relaxed),
            p99_hop_us: self.p99_hop_us.load(Relaxed),
            queue_depth: self.queue_depth.load(Relaxed),
            errors: self.errors.load(Relaxed),
        }
    }
}

#[derive(Clone, Copy)]
struct Request {
    config: AnalysisConfig,
    visible: bool,
    revision: u64,
}

struct Control {
    requests: ArrayQueue<Request>,
    stop: AtomicBool,
    low_latency: AtomicBool,
    counters: Counters,
}

/// Coalesce control changes in a single slot. Result revisions prevent stale
/// snapshots from reappearing while an updated analysis plan warms up.
pub struct Worker {
    handle: Option<JoinHandle<()>>,
    control: Arc<Control>,
    reader: transport::Reader,
    request: Request,
}

impl Worker {
    pub fn spawn(input: Consumer<Frame>, config: AnalysisConfig) -> io::Result<Self> {
        let analyzer =
            Analyzer::new(config).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let request = Request {
            config,
            visible: true,
            revision: 0,
        };
        let control = Arc::new(Control {
            requests: ArrayQueue::new(1),
            stop: AtomicBool::new(false),
            low_latency: AtomicBool::new(false),
            counters: Counters::default(),
        });
        let (publisher, reader) = transport::pair();
        let shared = control.clone();
        let handle = thread::Builder::new()
            .name("meter-analysis".into())
            .spawn(move || run(input, analyzer, publisher, request, &shared))?;
        Ok(Self {
            handle: Some(handle),
            control,
            reader,
            request,
        })
    }

    pub fn configure(&mut self, config: AnalysisConfig) -> Result<(), &'static str> {
        config.validate()?;
        if self.request.config != config {
            self.request.config = config;
            self.reset();
        }
        Ok(())
    }

    pub fn set_visible(&mut self, visible: bool) {
        if visible != self.request.visible {
            self.request.visible = visible;
            self.reset();
        }
    }

    /// Publish the most recent waveform, bands, scope, stereo and levels
    /// between STFT hops. Before the first full FFT, spectrum arrays are empty.
    /// Toggling this option does not reset the audio or loudness histories.
    pub fn set_low_latency(&self, enabled: bool) {
        self.control.low_latency.store(enabled, Relaxed);
        if let Some(handle) = &self.handle {
            handle.thread().unpark();
        }
    }

    pub fn reset(&mut self) {
        self.request.revision = self.request.revision.wrapping_add(1);
        self.reader.drain(self.request.revision, |_| {});
        self.control.requests.force_push(self.request);
        if let Some(handle) = &self.handle {
            handle.thread().unpark();
        }
    }

    pub fn clear_view(&mut self) {
        self.reset();
    }

    pub fn latest(&mut self) -> Option<&Snapshot> {
        self.reader.latest(self.request.revision)
    }

    pub fn drain_columns(&mut self, visit: impl FnMut(&Column)) {
        self.reader.drain(self.request.revision, visit);
    }

    pub fn metrics(&self) -> Metrics {
        self.control.counters.read()
    }

    pub fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            self.control.stop.store(true, Relaxed);
            handle.thread().unpark();
            if handle.join().is_err() {
                self.control.counters.errors.fetch_add(1, Relaxed);
            }
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run(
    mut input: Consumer<Frame>,
    mut analyzer: Analyzer,
    mut publisher: transport::Publisher,
    mut request: Request,
    control: &Control,
) {
    let counters = &control.counters;
    let mut durations = [0_u64; 256];
    let mut hop_time = Duration::ZERO;
    let mut last_packet = Instant::now();
    while !control.stop.load(Relaxed) {
        if let Some(next) = control.requests.pop() {
            if next.config != request.config {
                if analyzer.configure(next.config).is_err() {
                    counters.errors.fetch_add(1, Relaxed);
                    continue;
                }
            } else {
                analyzer.reset();
            }
            request = next;
            hop_time = Duration::ZERO;
        }

        let available = input.slots();
        counters.queue_depth.store(available, Relaxed);
        if available == 0 {
            let idle = last_packet.elapsed() > Duration::from_millis(250);
            let wait_ms = if request.visible && control.low_latency.load(Relaxed) {
                if idle { 4 } else { 2 }
            } else if idle {
                12
            } else {
                4
            };
            thread::park_timeout(Duration::from_millis(wait_ms));
            continue;
        }
        last_packet = Instant::now();
        let count = available.min(1024);
        if !request.visible {
            if let Ok(chunk) = input.read_chunk(count) {
                chunk.commit_all();
            }
            continue;
        }

        // Measure active processing over input bursts. Waiting for more PCM
        // must not count against the per-hop computation budget.
        let mut start = Instant::now();
        for _ in 0..count {
            let Ok(frame) = input.pop() else {
                break;
            };
            match analyzer.push(frame) {
                Ok(None) => continue,
                Ok(Some(_)) => {
                    let (column_drop, snapshot_drop) =
                        publisher.publish(request.revision, &mut analyzer.snapshot);
                    if column_drop {
                        counters.dropped_columns.fetch_add(1, Relaxed);
                    }
                    if snapshot_drop {
                        counters.dropped_snapshots.fetch_add(1, Relaxed);
                    }
                    let us = (hop_time + start.elapsed()).as_micros() as u64;
                    let i = counters.hops.fetch_add(1, Relaxed) as usize;
                    counters.last_hop_us.store(us, Relaxed);
                    durations[i % durations.len()] = us;
                    if i < 16 || i % 16 == 15 {
                        let mut sorted = durations;
                        let n = (i + 1).min(sorted.len());
                        let p = (99 * n).div_ceil(100) - 1;
                        let (_, p99, _) = sorted[..n].select_nth_unstable(p);
                        counters.p99_hop_us.store(*p99, Relaxed);
                    }
                }
                Err(_) => {
                    counters.errors.fetch_add(1, Relaxed);
                    analyzer.reset();
                }
            }
            start = Instant::now();
            hop_time = Duration::ZERO;
        }
        if count == available && control.low_latency.load(Relaxed) {
            match analyzer.preview() {
                Ok(true) => {
                    if publisher.publish_view(request.revision, &mut analyzer.snapshot) {
                        counters.dropped_snapshots.fetch_add(1, Relaxed);
                    }
                }
                Ok(false) => {}
                Err(_) => {
                    counters.errors.fetch_add(1, Relaxed);
                    analyzer.reset();
                }
            }
        }
        counters.gaps.store(analyzer.gaps(), Relaxed);
        hop_time += start.elapsed();
    }
}
