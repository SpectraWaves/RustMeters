use std::{
    io::{self, Write},
    thread::{self, JoinHandle},
    time::Duration,
};

use audio_core::{Format, FormatError, Frame, PacketTime};
use audio_ipc::{MAX_FRAMES, StreamWriter};
use rtrb::{Consumer, Producer, RingBuffer};

pub const CAPACITY: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transfer {
    pub accepted: usize,
    pub dropped: usize,
    pub disconnected: bool,
}

/// Construct and finish on a control thread. Only process() belongs on the host
/// audio path. A new source or format requires a new bridge with a fresh epoch.
pub struct Bridge<W> {
    tx: Producer<Frame>,
    worker: JoinHandle<io::Result<W>>,
    format: Format,
    epoch: u64,
    index: u64,
    pending_gap: bool,
    require_continuity: bool,
}

impl<W: Write + Send + 'static> Bridge<W> {
    pub fn stream(writer: W, format: Format, epoch: u64) -> io::Result<Self> {
        Self::spawn(format, epoch, false, move |rx| {
            let mut stream = StreamWriter::new(writer);
            drain(rx, |batch| stream.send(batch))?;
            stream.finish()
        })
    }
}

impl<W: Send + 'static> Bridge<W> {
    pub(crate) fn spawn(
        format: Format,
        epoch: u64,
        require_continuity: bool,
        run: impl FnOnce(Consumer<Frame>) -> io::Result<W> + Send + 'static,
    ) -> io::Result<Self> {
        let (tx, rx) = RingBuffer::new(CAPACITY);
        let worker = thread::Builder::new()
            .name("audio-bridge".into())
            .spawn(move || run(rx))?;
        Ok(Self {
            tx,
            worker,
            format,
            epoch,
            index: 0,
            pending_gap: false,
            require_continuity,
        })
    }

    /// Copy read-only planar channels into a bounded ring, never waiting for I/O.
    /// Invalid host buffers are rejected and mark the next accepted block as a gap.
    pub fn process(
        &mut self,
        left: &[f32],
        right: Option<&[f32]>,
        time: PacketTime,
    ) -> Result<Transfer, FormatError> {
        let channels = if right.is_some() { 2 } else { 1 };
        if channels != self.format.channels() {
            self.pending_gap = true;
            return Err(FormatError::LayoutMismatch {
                expected: self.format.channels(),
                actual: channels,
            });
        }
        let right = right.unwrap_or(left);
        if left.len() != right.len() {
            self.pending_gap = true;
            return Err(FormatError::IncompleteFrame);
        }

        let disconnected = self.tx.is_abandoned();
        let accepted = if disconnected {
            0
        } else {
            self.tx.slots().min(left.len())
        };
        let dropped = left.len() - accepted;
        self.pending_gap |= time.gap;
        if accepted > 0 {
            let chunk = self
                .tx
                .write_chunk_uninit(accepted)
                .expect("single writer reserved enough slots");
            let sample = |x: f32| {
                if time.silent || !x.is_finite() {
                    0.0
                } else {
                    x
                }
            };
            let sample_rate = self.format.sample_rate();
            chunk.fill_from_iter((0..accepted).map(|n| Frame {
                epoch: self.epoch,
                index: self.index.wrapping_add(n as u64),
                sample_rate,
                channels,
                left: sample(left[n]),
                right: sample(right[n]),
                gap: n == 0 && self.pending_gap,
                silent: time.silent,
                timestamp_ns: time.at_frame(n, sample_rate),
            }));
            self.pending_gap = false;
        }
        self.pending_gap |= dropped != 0;
        self.index = self.index.wrapping_add(left.len() as u64);
        Ok(Transfer {
            accepted,
            dropped,
            disconnected,
        })
    }

    /// Close the producer, drain all pending frames and observe I/O failures.
    /// The caller must arrange timeouts for a potentially blocking stream writer.
    pub fn finish(self) -> io::Result<W> {
        drop(self.tx);
        self.worker.thread().unpark();
        let writer = self
            .worker
            .join()
            .map_err(|_| io::Error::other("Bridge writer terminated unexpectedly"))??;
        if self.require_continuity && self.pending_gap {
            return Err(io::Error::other("Recording ended with an audio gap"));
        }
        Ok(writer)
    }
}

pub(crate) fn drain(
    mut rx: Consumer<Frame>,
    mut write: impl FnMut(&[Frame]) -> io::Result<()>,
) -> io::Result<()> {
    let mut batch = [Frame::default(); MAX_FRAMES];
    loop {
        // Check abandonment before queue depth so the final published block is drained.
        let done = rx.is_abandoned();
        let count = rx.slots().min(MAX_FRAMES);
        if count == 0 {
            if done {
                return Ok(());
            }
            thread::park_timeout(Duration::from_millis(2));
            continue;
        }
        for frame in &mut batch[..count] {
            *frame = rx.pop().expect("single reader has checked queue depth");
        }
        write(&batch[..count])?;
    }
}
