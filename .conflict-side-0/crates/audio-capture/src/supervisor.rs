use std::{
    mem,
    sync::{Arc, Condvar, Mutex, atomic::Ordering::Relaxed},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use audio_core::Frame;
use rtrb::{Consumer, RingBuffer};

use crate::{
    CAPACITY, ChannelRouting, Device, Metrics, Source, SourceAccessPolicy, SourceRegistry,
    backend::{Backend, Session},
    device,
    metrics::Counters,
    routing::AtomicRouting,
    transport::ProducerSlot,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Stopped,
    Starting,
    Running,
    Reconfiguring,
    Recovering,
    Error,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub state: State,
    pub detail: String,
    pub sample_rate: u32,
    pub channels: u8,
    /// Physical channel count of the open source (1..=32) for Channel Routing UI.
    pub source_channels: u16,
    pub epoch: u64,
}

enum Command {
    Start(Source),
    Stop,
}

#[derive(Default)]
struct Requests {
    change: Option<Command>,
    policy: Option<SourceAccessPolicy>,
    refresh: bool,
    shutdown: bool,
}

impl Requests {
    fn empty(&self) -> bool {
        self.change.is_none() && self.policy.is_none() && !self.refresh && !self.shutdown
    }
}

struct Shared {
    requests: Mutex<Requests>,
    wake: Condvar,
    devices: Mutex<Arc<[Device]>>,
    status: Mutex<Status>,
    counters: Arc<Counters>,
    routing: Arc<AtomicRouting>,
}

impl Shared {
    fn request(&self, update: impl FnOnce(&mut Requests)) {
        update(&mut self.requests.lock().unwrap());
        self.wake.notify_one();
    }

    fn wait(&self, timeout: Option<Duration>) -> Requests {
        let guard = self.requests.lock().unwrap();
        let mut requests = if let Some(timeout) = timeout {
            self.wake
                .wait_timeout_while(guard, timeout, |r| r.empty())
                .unwrap()
                .0
        } else {
            self.wake.wait_while(guard, |r| r.empty()).unwrap()
        };
        mem::take(&mut requests)
    }

    fn set(&self, epoch: u64, state: State, detail: impl Into<String>) {
        *self.status.lock().unwrap() = Status {
            state,
            detail: detail.into(),
            epoch,
            ..Status::default()
        };
    }
}

/// Non-RT control handle. Commands coalesce to a bounded latest request. Creating
/// the handle enumerates devices but never opens an audio stream until `start()`.
pub struct Capture {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Capture {
    pub fn new() -> std::io::Result<(Self, Consumer<Frame>)> {
        Self::with_registry(SourceRegistry::standard(), SourceAccessPolicy::All)
    }

    /// Construct a capture supervisor with a custom modular `SourceRegistry` and
    /// `SourceAccessPolicy` (e.g. input-only, OS-output-only, or DAW-only builds).
    pub fn with_registry(
        registry: SourceRegistry,
        policy: SourceAccessPolicy,
    ) -> std::io::Result<(Self, Consumer<Frame>)> {
        let (producer, consumer) = RingBuffer::new(CAPACITY);
        let initial_devices: Vec<Device> = device::defaults()
            .into_iter()
            .filter(|d| policy.allows(d.category))
            .collect();
        let shared = Arc::new(Shared {
            requests: Mutex::new(Requests {
                refresh: true,
                ..Requests::default()
            }),
            wake: Condvar::new(),
            devices: Mutex::new(initial_devices.into()),
            status: Mutex::new(Status::default()),
            counters: Arc::new(Counters::new()),
            routing: Arc::new(AtomicRouting::default()),
        });
        let worker = shared.clone();
        let thread = thread::Builder::new()
            .name("audio-control".into())
            .spawn(move || {
                supervise(
                    worker,
                    Arc::new(Mutex::new(Some(producer))),
                    registry,
                    policy,
                );
            })?;
        Ok((
            Self {
                shared,
                thread: Some(thread),
            },
            consumer,
        ))
    }

    pub fn start(&self, source: Source) {
        self.shared
            .request(|r| r.change = Some(Command::Start(source)));
    }

    pub fn stop(&self) {
        self.shared.request(|r| r.change = Some(Command::Stop));
    }

    pub fn refresh(&self) {
        self.shared.request(|r| r.refresh = true);
    }

    /// Live lock-free stereo channel routing update (zero glitches, no stream restart).
    pub fn set_routing(&self, routing: ChannelRouting) {
        self.shared.routing.store(routing);
    }

    /// Update source access policy and refresh visible devices accordingly.
    pub fn set_access_policy(&self, policy: SourceAccessPolicy) {
        self.shared.request(|r| {
            r.policy = Some(policy);
            r.refresh = true;
        });
    }

    pub fn status(&self) -> Status {
        let mut status = self.shared.status.lock().unwrap().clone();
        if status.state != State::Error && self.thread.as_ref().is_some_and(JoinHandle::is_finished)
        {
            status.state = State::Error;
            status.detail = "Audio controller exited unexpectedly".into();
        }
        status
    }

    pub fn devices(&self) -> Vec<Device> {
        self.device_snapshot().to_vec()
    }

    /// Cheap, immutable device list for a render pass. Device discovery never
    /// holds this lock during backend calls.
    pub fn device_snapshot(&self) -> Arc<[Device]> {
        self.shared.devices.lock().unwrap().clone()
    }

    /// Blocking one-shot discovery for command-line use. Keep COM initialization
    /// separate from any STA on the caller's thread.
    pub fn enumerate() -> std::io::Result<Vec<Device>> {
        Self::enumerate_with_policy(SourceAccessPolicy::All)
    }

    pub fn enumerate_with_policy(policy: SourceAccessPolicy) -> std::io::Result<Vec<Device>> {
        thread::Builder::new()
            .name("audio-enumerate".into())
            .spawn(move || {
                #[cfg(windows)]
                let _apartment = crate::windows::Apartment::new()
                    .map_err(|e| std::io::Error::other(e.to_string()))?;
                Ok(SourceRegistry::standard().enumerate(policy))
            })?
            .join()
            .map_err(|_| std::io::Error::other("Device discovery worker terminated unexpectedly"))?
    }

    pub fn metrics(&self) -> Metrics {
        self.shared.counters.snapshot()
    }

    pub fn shutdown(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.shared.request(|r| r.shutdown = true);
            if thread.join().is_err() {
                self.shared
                    .set(0, State::Error, "Audio controller failed during shutdown");
            }
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn retry_delay(attempt: u32) -> Option<Duration> {
    (attempt < 4).then(|| Duration::from_millis(250 << attempt))
}

fn supervise(
    shared: Arc<Shared>,
    producer: ProducerSlot,
    registry: SourceRegistry,
    mut policy: SourceAccessPolicy,
) {
    #[cfg(windows)]
    let _apartment = match crate::windows::Apartment::new() {
        Ok(apartment) => apartment,
        Err(error) => {
            shared.set(0, State::Error, error.to_string());
            return;
        }
    };

    let mut epoch = 0u64;
    let mut active: Option<Backend> = None;
    let mut source: Option<Source> = None;
    let mut retry: Option<Instant> = None;
    let mut failures = 0;
    let mut started = Instant::now();

    loop {
        let timeout = if active.is_some() {
            Some(Duration::from_millis(100))
        } else {
            retry.map(|when| when.saturating_duration_since(Instant::now()))
        };
        let requests = shared.wait(timeout);
        if requests.shutdown {
            drop(active);
            shared.counters.reset_packet_state();
            shared.set(epoch, State::Stopped, "");
            break;
        }

        if let Some(next_policy) = requests.policy {
            policy = next_policy;
        }

        if requests.refresh {
            let devices = registry.enumerate(policy).into();
            *shared.devices.lock().unwrap() = devices;
        }

        let mut open = retry.is_some_and(|when| when <= Instant::now());
        if let Some(change) = requests.change {
            failures = 0;
            retry = None;
            match change {
                Command::Stop => {
                    drop(active.take());
                    source = None;
                    shared.counters.reset_packet_state();
                    shared.set(epoch, State::Stopped, "");
                    continue;
                }
                Command::Start(next) => {
                    source = Some(next);
                    open = true;
                }
            }
        }

        let error = if open {
            let Some(selected) = source.clone() else {
                continue;
            };
            let switching = active.is_some();
            shared.set(
                epoch,
                if switching {
                    State::Reconfiguring
                } else {
                    State::Starting
                },
                "Opening audio source",
            );
            drop(active.take());
            shared.counters.reset_packet_state();
            epoch = epoch.wrapping_add(1);
            retry = None;
            let session = Session {
                epoch,
                counters: shared.counters.clone(),
                producer: producer.clone(),
                routing: shared.routing.clone(),
            };
            let detail = match &selected {
                Source::DawBridge { port } => format!("DAW Bridge listening on 127.0.0.1:{port}"),
                Source::Vst3 { id, .. } => format!("VST3 · {id}"),
                Source::Process { name, pid } => format!("App loopback: {name} (PID {pid})"),
                _ => String::new(),
            };
            match registry.open(selected, session, policy) {
                Ok((stream, info)) => {
                    active = Some(stream);
                    started = Instant::now();
                    *shared.status.lock().unwrap() = Status {
                        state: State::Running,
                        detail,
                        sample_rate: info.format.sample_rate(),
                        channels: info.format.channels(),
                        source_channels: info.source_channels,
                        epoch,
                    };
                    None
                }
                Err(error) => Some(error.to_string()),
            }
        } else if let Some(stream) = &mut active {
            if started.elapsed() > Duration::from_secs(5) {
                failures = 0;
            }
            stream.failure()
        } else {
            None
        };

        if let Some(message) = error {
            drop(active.take());
            shared.counters.errors.fetch_add(1, Relaxed);
            shared.counters.reset_packet_state();
            if let Some(delay) = retry_delay(failures) {
                retry = Some(Instant::now() + delay);
                failures += 1;
                shared.set(
                    epoch,
                    State::Recovering,
                    format!("{message} · Retry {failures}/4"),
                );
            } else {
                shared.set(epoch, State::Error, message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exponential_retry_is_bounded() {
        let waits: Vec<_> = (0..50)
            .map_while(retry_delay)
            .map(|d| d.as_millis())
            .collect();
        assert_eq!(waits, [250, 500, 1000, 2000]);
    }
}
