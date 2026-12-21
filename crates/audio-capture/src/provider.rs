use std::sync::Arc;

use audio_core::Format;

use crate::{
    Device, Source, SourceAccessPolicy, SourceCategory,
    backend::{Backend, Result, Session},
    device::DEFAULT_DAW_BRIDGE_PORT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamInfo {
    /// Stereo/mono format fed to the analysis ring buffer.
    pub format: Format,
    /// Actual physical channel count on the underlying device (1..=32).
    pub source_channels: u16,
}

/// Pluggable audio source provider trait. New OS backends, DAW plugins, ASIO
/// adapters, or network audio streams can be added without modifying core capture.
pub trait AudioSourceProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn category(&self) -> SourceCategory;
    fn enumerate(&self) -> Vec<Device>;
    fn supports(&self, source: &Source) -> bool;
    fn open(&self, source: Source, session: Session) -> Result<(Backend, StreamInfo)>;
}

/// Extensible registry of audio source providers with policy-based access control.
#[derive(Clone, Default)]
pub struct SourceRegistry {
    providers: Vec<Arc<dyn AudioSourceProvider>>,
}

impl SourceRegistry {
    pub fn empty() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    pub fn register(&mut self, provider: Arc<dyn AudioSourceProvider>) {
        self.providers.push(provider);
    }

    /// Standard multi-provider registry covering OS output loopback, hardware
    /// inputs, per-app/DAW process loopback, direct DAW IPC bridge, and synthetic signals.
    pub fn standard() -> Self {
        let mut reg = Self::empty();
        #[cfg(windows)]
        reg.register(Arc::new(WasapiLoopbackProvider));
        #[cfg(target_os = "linux")]
        reg.register(Arc::new(crate::linux::Monitor));
        #[cfg(target_os = "linux")]
        reg.register(Arc::new(crate::linux::Applications));
        reg.register(Arc::new(CpalInputProvider));
        #[cfg(windows)]
        reg.register(Arc::new(WasapiProcessProvider));
        reg.register(Arc::new(DawBridgeProvider));
        reg.register(Arc::new(SyntheticProvider));
        reg
    }

    pub fn enumerate(&self, policy: SourceAccessPolicy) -> Vec<Device> {
        let mut out = Vec::new();
        for provider in &self.providers {
            if !policy.allows(provider.category()) {
                continue;
            }
            out.extend(provider.enumerate());
        }
        out
    }

    pub fn open(
        &self,
        source: Source,
        session: Session,
        policy: SourceAccessPolicy,
    ) -> Result<(Backend, StreamInfo)> {
        if !policy.allows_source(&source) {
            return Err(format!(
                "Audio source {:?} is restricted by current access policy {:?}",
                source.category(),
                policy
            )
            .into());
        }
        for provider in &self.providers {
            if provider.supports(&source) {
                return provider.open(source, session);
            }
        }
        Err("No registered audio source provider supports this source".into())
    }
}

#[cfg(windows)]
pub struct WasapiLoopbackProvider;

#[cfg(windows)]
impl AudioSourceProvider for WasapiLoopbackProvider {
    fn id(&self) -> &'static str {
        "windows-wasapi-loopback"
    }

    fn category(&self) -> SourceCategory {
        SourceCategory::SystemOutput
    }

    fn enumerate(&self) -> Vec<Device> {
        let mut list = vec![Device::new(
            "Default Output (All OS Audio)",
            Source::Loopback(None),
        )];
        if let Err(error) = crate::windows::enumerate_outputs(&mut list) {
            tracing::warn!(%error, "Could not enumerate output endpoints");
        }
        list
    }

    fn supports(&self, source: &Source) -> bool {
        matches!(source, Source::Loopback(_))
    }

    fn open(&self, source: Source, session: Session) -> Result<(Backend, StreamInfo)> {
        let Source::Loopback(id) = source else {
            return Err("Invalid source for WASAPI loopback".into());
        };
        Backend::worker("wasapi-loopback", move |ready, stop| {
            crate::windows::capture(id, session, ready, stop)
        })
    }
}

pub struct CpalInputProvider;

impl AudioSourceProvider for CpalInputProvider {
    fn id(&self) -> &'static str {
        "cpal-audio-input"
    }

    fn category(&self) -> SourceCategory {
        SourceCategory::AudioInput
    }

    fn enumerate(&self) -> Vec<Device> {
        let mut list = vec![Device::new("Default Input", Source::Input(None))];
        if let Err(error) = crate::cpal_input::enumerate(&mut list) {
            tracing::warn!(%error, "Could not enumerate audio inputs");
        }
        list
    }

    fn supports(&self, source: &Source) -> bool {
        matches!(source, Source::Input(_))
    }

    fn open(&self, source: Source, session: Session) -> Result<(Backend, StreamInfo)> {
        let Source::Input(id) = source else {
            return Err("Invalid source for CPAL input".into());
        };
        crate::cpal_input::open(id, session)
    }
}

#[cfg(windows)]
pub struct WasapiProcessProvider;

#[cfg(windows)]
impl AudioSourceProvider for WasapiProcessProvider {
    fn id(&self) -> &'static str {
        "windows-wasapi-process-loopback"
    }

    fn category(&self) -> SourceCategory {
        SourceCategory::Application
    }

    fn enumerate(&self) -> Vec<Device> {
        let mut list = Vec::new();
        if let Err(error) = crate::windows::enumerate_sessions(&mut list) {
            tracing::warn!(%error, "Could not enumerate OS audio sessions");
        }
        list
    }

    fn supports(&self, source: &Source) -> bool {
        matches!(source, Source::Process { .. })
    }

    fn open(&self, source: Source, session: Session) -> Result<(Backend, StreamInfo)> {
        let Source::Process { pid, .. } = source else {
            return Err("Invalid source for WASAPI process loopback".into());
        };
        Backend::worker("wasapi-process", move |ready, stop| {
            crate::windows::capture_process(pid, session, ready, stop)
        })
    }
}

pub struct DawBridgeProvider;

impl AudioSourceProvider for DawBridgeProvider {
    fn id(&self) -> &'static str {
        "local-daw-ipc-bridge"
    }

    fn category(&self) -> SourceCategory {
        SourceCategory::DawBridge
    }

    fn enumerate(&self) -> Vec<Device> {
        vec![
            Device::new(
                format!("DAW Bridge (127.0.0.1:{DEFAULT_DAW_BRIDGE_PORT})"),
                Source::DawBridge {
                    port: DEFAULT_DAW_BRIDGE_PORT,
                },
            )
            .with_channels(2),
        ]
        .into_iter()
        .chain(audio_ipc::discovery::instances().into_iter().map(|i| {
            Device::new(
                format!("VST3 · {}", i.id),
                Source::Vst3 {
                    port: i.port,
                    id: i.id,
                    sample_rate: i.sample_rate,
                },
            )
            .with_channels(2)
        }))
        .collect()
    }

    fn supports(&self, source: &Source) -> bool {
        matches!(source, Source::DawBridge { .. } | Source::Vst3 { .. })
    }

    fn open(&self, source: Source, session: Session) -> Result<(Backend, StreamInfo)> {
        if let Source::Vst3 {
            port,
            id,
            sample_rate,
        } = source
        {
            return Backend::worker("vst3-instance", move |ready, stop| {
                crate::daw_bridge::connect_instance(port, &id, sample_rate, session, ready, stop)
            });
        }
        let Source::DawBridge { port } = source else {
            return Err("Invalid source for DAW bridge".into());
        };
        Backend::worker("daw-bridge", move |ready, stop| {
            crate::daw_bridge::run(port, session, ready, stop)
        })
    }
}

pub struct SyntheticProvider;

impl AudioSourceProvider for SyntheticProvider {
    fn id(&self) -> &'static str {
        "synthetic-test-source"
    }

    fn category(&self) -> SourceCategory {
        SourceCategory::Synthetic
    }

    fn enumerate(&self) -> Vec<Device> {
        vec![
            Device::new("Demo · Stereo", Source::Demo).with_channels(2),
            Device::new("Demo · Silence", Source::Silence).with_channels(2),
        ]
    }

    fn supports(&self, source: &Source) -> bool {
        matches!(source, Source::Demo | Source::Silence)
    }

    fn open(&self, source: Source, session: Session) -> Result<(Backend, StreamInfo)> {
        let silent = source == Source::Silence;
        Backend::worker("demo-source", move |ready, stop| {
            crate::backend::demo(silent, session, ready, stop)
        })
    }
}
