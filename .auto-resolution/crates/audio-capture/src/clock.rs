use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};

/// Both CPAL's WASAPI capture timestamps and WASAPI's packet timestamps are
/// derived from QPC. Read the current QPC only on the UI side, never per sample.
#[cfg(windows)]
pub(crate) fn now_ns() -> Option<u64> {
    use ::windows::Win32::System::Performance::{
        QueryPerformanceCounter, QueryPerformanceFrequency,
    };
    let mut ticks = 0;
    let mut hz = 0;
    // SAFETY: both API calls write a single i64 into valid, live local storage.
    unsafe {
        QueryPerformanceFrequency(&mut hz).ok()?;
        QueryPerformanceCounter(&mut ticks).ok()?;
    }
    let nanos = u128::try_from(ticks)
        .ok()?
        .checked_mul(1_000_000_000)?
        .checked_div(u128::try_from(hz).ok()?)?;
    nanos.try_into().ok()
}

#[cfg(not(windows))]
pub(crate) fn now_ns() -> Option<u64> {
    // Other hosts may use a different origin or a device-relative clock.
    None
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Anchor {
    pub epoch: u64,
    pub index: u64,
    pub contiguous: u64,
    pub rate: u32,
    pub timestamp_ns: u64,
}

impl Anchor {
    pub fn age_ms(self, epoch: u64, sample: u64, now_ns: u64) -> Option<f32> {
        let behind = self.index.wrapping_sub(sample);
        if epoch != self.epoch
            || behind >= self.contiguous
            || self.timestamp_ns == 0
            || self.rate == 0
        {
            return None;
        }
        let elapsed = now_ns.checked_sub(self.timestamp_ns)?;
        Some((elapsed as f64 / 1e6 + behind as f64 * 1e3 / self.rate as f64) as f32)
    }
}

/// Exactly one active writer. Mark the sequence odd while replacing fields.
/// A concurrent reader discards a torn observation instead of spinning.
#[derive(Default)]
pub(crate) struct PublishedClock {
    serial: AtomicU64,
    epoch: AtomicU64,
    index: AtomicU64,
    contiguous: AtomicU64,
    rate: AtomicU32,
    timestamp_ns: AtomicU64,
}

impl PublishedClock {
    pub fn publish(&self, anchor: Anchor) {
        self.serial.fetch_add(1, SeqCst);
        self.epoch.store(anchor.epoch, SeqCst);
        self.index.store(anchor.index, SeqCst);
        self.contiguous.store(anchor.contiguous, SeqCst);
        self.rate.store(anchor.rate, SeqCst);
        self.timestamp_ns.store(anchor.timestamp_ns, SeqCst);
        self.serial.fetch_add(1, SeqCst);
    }

    pub fn snapshot(&self) -> Option<Anchor> {
        let before = self.serial.load(SeqCst);
        let anchor = Anchor {
            epoch: self.epoch.load(SeqCst),
            index: self.index.load(SeqCst),
            contiguous: self.contiguous.load(SeqCst),
            rate: self.rate.load(SeqCst),
            timestamp_ns: self.timestamp_ns.load(SeqCst),
        };
        (before.is_multiple_of(2) && before == self.serial.load(SeqCst) && anchor.timestamp_ns != 0)
            .then_some(anchor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_includes_packet_age_and_distance_to_fft_center_only_in_current_run() {
        let published = PublishedClock::default();
        let anchor = Anchor {
            epoch: 7,
            index: 9_000,
            contiguous: 4096,
            rate: 48_000,
            timestamp_ns: 1_000_000_000,
        };
        published.publish(anchor);
        let clock = published.snapshot().unwrap();
        let now = 1_004_000_000;
        assert_eq!(clock.age_ms(7, 9_000 - 2_400, now), Some(54.0));
        assert_eq!(clock.age_ms(8, 9_000, now), None);
        assert_eq!(clock.age_ms(7, 9_001, now), None);
        assert_eq!(clock.age_ms(7, 9_000 - 4096, now), None);
        published.publish(Anchor::default());
        assert!(published.snapshot().is_none());
    }
}
