use std::{
    sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

use crate::clock::{self, Anchor, PublishedClock};

pub(crate) const STALE_MS: u64 = 64;

/// Cumulative counters. An empty queue is distinct from silent PCM.
#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics {
    pub attempted: u64,
    pub accepted: u64,
    pub dropped: u64,
    pub gaps: u64,
    pub errors: u64,
    pub silent: u64,
    /// Occupied slots as sampled by the producer at the last packet boundary.
    pub queue_depth: usize,
    pub stale: bool,
    /// Explicit silence flag, or at least 20 ms of digital zero.
    pub last_silent: bool,
    /// Zero unless built with callback-timing.
    pub max_callback_ns: u64,
    anchor: Option<Anchor>,
}

impl Metrics {
    /// Estimated age on the Windows capture clock, before GPU and display latency.
    /// Unknown clocks and samples preceding a discontinuity return None.
    pub fn sample_age_ms(&self, epoch: u64, sample: u64) -> Option<f32> {
        if self.stale {
            return None;
        }
        self.anchor?.age_ms(epoch, sample, clock::now_ns()?)
    }
}

pub(crate) struct Counters {
    pub start: Instant,
    pub accepted: AtomicU64,
    pub dropped: AtomicU64,
    pub gaps: AtomicU64,
    pub errors: AtomicU64,
    pub silent: AtomicU64,
    pub depth: AtomicUsize,
    pub last_silent: AtomicBool,
    pub last_packet_ms: AtomicU64,
    pub max_callback_ns: AtomicU64,
    pub clock: PublishedClock,
}

impl Counters {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            accepted: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            gaps: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            silent: AtomicU64::new(0),
            depth: AtomicUsize::new(0),
            last_silent: AtomicBool::new(false),
            last_packet_ms: AtomicU64::new(u64::MAX),
            max_callback_ns: AtomicU64::new(0),
            clock: PublishedClock::default(),
        }
    }

    pub fn snapshot(&self) -> Metrics {
        let accepted = self.accepted.load(Relaxed);
        let dropped = self.dropped.load(Relaxed);
        let last = self.last_packet_ms.load(Relaxed);
        Metrics {
            attempted: accepted.wrapping_add(dropped),
            accepted,
            dropped,
            gaps: self.gaps.load(Relaxed),
            errors: self.errors.load(Relaxed),
            silent: self.silent.load(Relaxed),
            queue_depth: self.depth.load(Relaxed),
            stale: last == u64::MAX || self.now_ms().saturating_sub(last) >= STALE_MS,
            last_silent: self.last_silent.load(Relaxed),
            max_callback_ns: self.max_callback_ns.load(Relaxed),
            anchor: self.clock.snapshot(),
        }
    }

    pub fn reset_packet_state(&self) {
        self.clock.publish(Anchor::default());
        self.last_packet_ms.store(u64::MAX, Relaxed);
        self.last_silent.store(false, Relaxed);
        self.depth.store(0, Relaxed);
    }

    pub fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
}
