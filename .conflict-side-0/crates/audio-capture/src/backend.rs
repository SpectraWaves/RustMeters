use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use audio_core::{Format, PacketTime};

use crate::{
    AudioSink, metrics::Counters, provider::StreamInfo, routing::AtomicRouting,
    transport::ProducerSlot,
};

pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub struct Session {
    pub epoch: u64,
    pub(crate) counters: Arc<Counters>,
    pub(crate) producer: ProducerSlot,
    pub routing: Arc<AtomicRouting>,
}

impl Session {
    /// Called during setup only. A new session cannot acquire the queue until
    /// the preceding stream has been stopped and joined.
    pub fn bind(self, format: Format) -> Result<AudioSink> {
        let producer = self
            .producer
            .lock()
            .unwrap()
            .take()
            .ok_or("Previous stream is still active")?;
        Ok(AudioSink::from_producer(
            self.epoch,
            format,
            producer,
            self.counters,
            Some(self.producer),
        ))
    }
}

pub enum Backend {
    #[cfg(target_os = "linux")]
    DefaultMonitor {
        stream: Box<Backend>,
        name: String,
        checked: Instant,
    },
    Input {
        _stream: cpal::Stream,
        failed: Arc<AtomicBool>,
    },
    Worker {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<std::result::Result<(), String>>>,
    },
}

pub(crate) type Ready = mpsc::SyncSender<StreamInfo>;

impl Backend {
    pub(crate) fn worker(
        name: &str,
        run: impl FnOnce(Ready, &AtomicBool) -> Result<()> + Send + 'static,
    ) -> Result<(Self, StreamInfo)> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let (ready, started) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name(name.into())
            .spawn(move || run(ready, &worker_stop).map_err(|error| error.to_string()))?;
        match started.recv() {
            Ok(info) => Ok((
                Self::Worker {
                    stop,
                    thread: Some(thread),
                },
                info,
            )),
            Err(_) => Err(worker_error(thread).into()),
        }
    }

    pub fn failure(&mut self) -> Option<String> {
        match self {
            #[cfg(target_os = "linux")]
            Self::DefaultMonitor {
                stream,
                name,
                checked,
            } => {
                // Device discovery runs on the supervisor, never on the PCM reader.
                if checked.elapsed() >= Duration::from_secs(2) {
                    *checked = Instant::now();
                    if let Ok(current) = crate::linux::default_sink()
                        && current != *name
                    {
                        return Some("Default output changed".into());
                    }
                }
                stream.failure()
            }
            Self::Input { failed, .. } if failed.load(Relaxed) => {
                Some("Input device changed or disconnected".into())
            }
            Self::Worker { thread, .. } if thread.as_ref()?.is_finished() => {
                Some(worker_error(thread.take()?))
            }
            _ => None,
        }
    }
}

fn worker_error(thread: JoinHandle<std::result::Result<(), String>>) -> String {
    match thread.join() {
        Ok(Err(message)) => message,
        _ => "Audio worker ended unexpectedly".into(),
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        if let Self::Worker { thread, stop } = self
            && let Some(thread) = thread.take()
        {
            stop.store(true, Relaxed);
            thread.thread().unpark();
            let _ = thread.join();
        }
        // Dropping CPAL's stream requests termination and joins its audio thread.
    }
}

pub(crate) fn demo(silent: bool, session: Session, ready: Ready, stop: &AtomicBool) -> Result<()> {
    const RATE: u32 = 48_000;
    const FRAMES: usize = 480;
    let format = Format::new(RATE, 2)?;
    let routing = session.routing.clone();
    let mut sink = session.bind(format)?;
    let mut packet = [0.0f32; FRAMES * 2];
    ready.send(StreamInfo {
        format,
        source_channels: 2,
    })?;
    let mut deadline = Instant::now();
    let period = Duration::from_millis(10);
    let mut index = 0u64;
    while !stop.load(Relaxed) {
        if !silent {
            // A deterministic bass pulse, chord and panned sweep for checking all meters.
            for (n, pair) in packet.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let sample = index.wrapping_add(n as u64);
                let t = (sample % (RATE * 8) as u64) as f32 / RATE as f32;
                let phase = std::f32::consts::TAU * t;
                let beat = (-9.0 * (t % 0.5)).exp();
                let chord = 0.14 * ((phase * 220.0).sin() + (phase * 330.0).sin());
                let mono = chord + 0.44 * beat * (phase * 55.0).sin();
                let sweep = 0.12 * (phase * (400.0 + 500.0 * t)).sin();
                let pan = (phase * 0.25).sin();
                pair[0] = mono + sweep * (1.0 + pan);
                pair[1] = mono + sweep * (1.0 - pan);
            }
        }
        let route = routing.load();
        sink.try_push_routed(
            &packet,
            2,
            route,
            PacketTime {
                silent,
                ..PacketTime::default()
            },
        )?;
        index = index.wrapping_add(FRAMES as u64);
        deadline += period;
        let now = Instant::now();
        if now.saturating_duration_since(deadline) > period * 5 {
            // No catch-up burst on resume after sleep.
            let missed = (now - deadline).as_nanos() / period.as_nanos();
            let missing = missed as u64 * FRAMES as u64;
            sink.discontinuity(missing);
            index = index.wrapping_add(missing);
            deadline = now;
        }
        thread::park_timeout(deadline.saturating_duration_since(now));
    }
    Ok(())
}
