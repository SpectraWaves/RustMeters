use std::sync::{Arc, Mutex, atomic::Ordering::Relaxed};

use audio_core::{Format, FormatError, Frame, PacketTime};
use cpal::{FromSample, Sample};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::{
    clock::Anchor,
    conversion::pcm,
    metrics::{Counters, Metrics},
    routing::ChannelRouting,
};

pub const CAPACITY: usize = 8192;

pub(crate) type ProducerSlot = Arc<Mutex<Option<Producer<Frame>>>>;

/// A single-writer sink. The producer moves into the callback for the entire stream
/// lifetime. Its return slot is touched only during teardown, never in push().
pub struct AudioSink {
    producer: Option<Producer<Frame>>,
    return_to: Option<ProducerSlot>,
    counters: Arc<Counters>,
    epoch: u64,
    index: u64,
    format: Format,
    pending_gap: bool,
    contiguous: u64,
    zero_run: u32,
}

impl AudioSink {
    pub fn new(epoch: u64, format: Format, capacity: usize) -> (Self, Consumer<Frame>) {
        let (producer, consumer) = RingBuffer::new(capacity);
        (
            Self::from_producer(epoch, format, producer, Arc::new(Counters::new()), None),
            consumer,
        )
    }

    pub(crate) fn from_producer(
        epoch: u64,
        format: Format,
        producer: Producer<Frame>,
        counters: Arc<Counters>,
        return_to: Option<ProducerSlot>,
    ) -> Self {
        Self {
            producer: Some(producer),
            return_to,
            counters,
            epoch,
            index: 0,
            format,
            pending_gap: false,
            contiguous: 0,
            zero_run: 0,
        }
    }

    pub fn metrics(&self) -> Metrics {
        self.counters.snapshot()
    }

    /// Report skipped frames upstream of the queue, e.g. a device-position jump.
    pub fn discontinuity(&mut self, missing: u64) {
        if !self.pending_gap {
            self.counters.gaps.fetch_add(1, Relaxed);
        }
        self.index = self.index.wrapping_add(missing);
        self.pending_gap = true;
        self.contiguous = 0;
        self.zero_run = 0;
    }

    /// Return the number of complete frames accepted. Drop any excess without waiting.
    pub fn try_push_frames<T: Sample>(
        &mut self,
        samples: &[T],
        time: PacketTime,
    ) -> Result<usize, FormatError>
    where
        f32: FromSample<T>,
    {
        let frames = self.format.frames(samples.len()).inspect_err(|_| {
            self.counters.errors.fetch_add(1, Relaxed);
            self.discontinuity(0);
        })?;
        Ok(self.push(frames, time, |i| pcm(samples[i])))
    }

    /// Push multi-channel interleaved samples with lock-free stereo channel routing.
    /// Zero allocations on the audio callback thread.
    pub fn try_push_routed<T: Sample>(
        &mut self,
        samples: &[T],
        source_channels: usize,
        routing: ChannelRouting,
        time: PacketTime,
    ) -> Result<usize, FormatError>
    where
        f32: FromSample<T>,
    {
        if source_channels == 0 || !samples.len().is_multiple_of(source_channels) {
            self.counters.errors.fetch_add(1, Relaxed);
            self.discontinuity(0);
            return Err(FormatError::IncompleteFrame);
        }
        let frames = samples.len() / source_channels;
        Ok(self.push_routed(frames, source_channels, routing, time, |i| pcm(samples[i])))
    }

    pub(crate) fn push(
        &mut self,
        frames: usize,
        time: PacketTime,
        get: impl Fn(usize) -> f32,
    ) -> usize {
        let ch = usize::from(self.format.channels());
        self.push_routed(frames, ch, ChannelRouting::default(), time, get)
    }

    pub(crate) fn push_routed(
        &mut self,
        frames: usize,
        source_channels: usize,
        routing: ChannelRouting,
        time: PacketTime,
        get: impl Fn(usize) -> f32,
    ) -> usize {
        #[cfg(feature = "callback-timing")]
        let started = std::time::Instant::now();
        if time.gap {
            self.discontinuity(0);
        }
        if frames == 0 || source_channels == 0 {
            return 0;
        }

        let tx = self.producer.as_mut().expect("producer exists until drop");
        let out_channels = self.format.channels();
        let sample_rate = self.format.sample_rate();
        let (left_idx, right_idx) = routing.indices(source_channels);
        let accepted = frames.min(tx.slots());
        if accepted > 0 {
            // No other producer exists. The reader can only increase available slots.
            let chunk = tx.write_chunk_uninit(accepted).expect("slots checked");
            chunk.fill_from_iter((0..accepted).map(|n| {
                let base = n * source_channels;
                let (left, right) = if time.silent {
                    (0.0, 0.0)
                } else {
                    let l = get(base + left_idx);
                    let r = if source_channels == 1 {
                        l
                    } else {
                        get(base + right_idx)
                    };
                    if routing.mono {
                        let m = (l + r) * 0.5;
                        (m, m)
                    } else {
                        (l, r)
                    }
                };
                self.zero_run = if left == 0.0 && right == 0.0 {
                    self.zero_run.saturating_add(1)
                } else {
                    0
                };
                Frame {
                    epoch: self.epoch,
                    index: self.index.wrapping_add(n as u64),
                    sample_rate,
                    channels: out_channels,
                    left,
                    right,
                    gap: n == 0 && self.pending_gap,
                    silent: time.silent,
                    timestamp_ns: time.at_frame(n, sample_rate),
                }
            }));
            self.pending_gap = false;
            self.contiguous = self.contiguous.saturating_add(accepted as u64);
            self.counters.accepted.fetch_add(accepted as u64, Relaxed);
        }
        self.counters
            .depth
            .store(tx.buffer().capacity() - tx.slots(), Relaxed);
        self.index = self.index.wrapping_add(frames as u64);
        if accepted < frames {
            self.counters
                .dropped
                .fetch_add((frames - accepted) as u64, Relaxed);
            self.discontinuity(0);
        }
        if time.silent {
            self.counters.silent.fetch_add(frames as u64, Relaxed);
        }
        self.counters.clock.publish(Anchor {
            epoch: self.epoch,
            index: self.index.wrapping_sub(1),
            contiguous: self.contiguous,
            rate: sample_rate,
            timestamp_ns: time.at_frame(frames - 1, sample_rate).unwrap_or_default(),
        });
        self.counters.last_silent.store(
            time.silent || self.zero_run >= sample_rate.div_ceil(50),
            Relaxed,
        );
        self.counters
            .last_packet_ms
            .store(self.counters.now_ms(), Relaxed);
        #[cfg(feature = "callback-timing")]
        self.counters
            .max_callback_ns
            .fetch_max(started.elapsed().as_nanos() as u64, Relaxed);
        accepted
    }

    /// Push smooth silent keepalive frames during idle OS loopback periods.
    pub(crate) fn push_silent(&mut self, frames: usize, timestamp_ns: Option<u64>) -> usize {
        self.push_routed(
            frames,
            usize::from(self.format.channels()),
            ChannelRouting::default(),
            PacketTime {
                timestamp_ns,
                gap: false,
                silent: true,
            },
            |_| 0.0,
        )
    }

    /// Push pre-decoded stereo `Frame`s (e.g. from `audio-ipc` DAW bridge), re-stamping
    /// onto this capture session's epoch and contiguous index.
    pub(crate) fn push_bridge_frames(
        &mut self,
        frames: &[Frame],
        routing: ChannelRouting,
    ) -> usize {
        if frames.is_empty() {
            return 0;
        }
        let has_gap = frames[0].gap;
        let all_silent = frames.iter().all(|f| f.silent);
        let ts = frames[0].timestamp_ns;
        self.push_routed(
            frames.len(),
            2,
            routing,
            PacketTime {
                timestamp_ns: ts,
                gap: has_gap,
                silent: all_silent,
            },
            |i| {
                let f = frames[i / 2];
                if i % 2 == 0 { f.left } else { f.right }
            },
        )
    }
}

impl Drop for AudioSink {
    fn drop(&mut self) {
        if let (Some(slot), Some(producer)) = (self.return_to.take(), self.producer.take()) {
            *slot.lock().unwrap() = Some(producer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_wrap_is_contiguous() {
        let (mut sink, mut rx) = AudioSink::new(7, Format::new(48_000, 1).unwrap(), 2);
        sink.index = u64::MAX;
        sink.try_push_frames(&[1.0, 0.5], PacketTime::default())
            .unwrap();
        let previous = rx.pop().unwrap();
        let frame = rx.pop().unwrap();
        assert_eq!(frame.index, 0);
        assert!(frame.follows(&previous));
    }

    #[test]
    fn multichannel_routing_selects_and_sums_channels() {
        let (mut sink, mut rx) = AudioSink::new(1, Format::new(48_000, 2).unwrap(), 8);
        // 6-channel interleaved frame: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]
        let packet = [0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6];
        let routing = ChannelRouting {
            left: 2,
            right: 5,
            mono: false,
        };
        assert_eq!(
            sink.try_push_routed(&packet, 6, routing, PacketTime::default()),
            Ok(1)
        );
        let f = rx.pop().unwrap();
        assert_eq!((f.left, f.right), (0.3, 0.6));

        let mono = ChannelRouting {
            left: 2,
            right: 5,
            mono: true,
        };
        assert_eq!(
            sink.try_push_routed(&packet, 6, mono, PacketTime::default()),
            Ok(1)
        );
        let m = rx.pop().unwrap();
        assert!((m.left - 0.45).abs() < 1e-6 && (m.right - 0.45).abs() < 1e-6);
    }
}
