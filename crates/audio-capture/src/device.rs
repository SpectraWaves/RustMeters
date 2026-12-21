/// Logical category of an audio source provider, enabling flexible access
/// partitioning (e.g. OS output only, hardware input only, or app/DAW only).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceCategory {
    SystemOutput,
    AudioInput,
    Application,
    DawBridge,
    Synthetic,
}

/// Access scope policy controlling which audio source categories can be
/// enumerated and opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SourceAccessPolicy {
    #[default]
    All,
    SystemOutputOnly,
    InputOnly,
    AppAndDawOnly,
}

impl SourceAccessPolicy {
    pub fn allows(self, category: SourceCategory) -> bool {
        match self {
            Self::All => true,
            Self::SystemOutputOnly => category == SourceCategory::SystemOutput,
            Self::InputOnly => category == SourceCategory::AudioInput,
            Self::AppAndDawOnly => {
                matches!(
                    category,
                    SourceCategory::Application | SourceCategory::DawBridge
                )
            }
        }
    }

    pub fn allows_source(self, source: &Source) -> bool {
        self.allows(source.category())
    }
}

pub const DEFAULT_DAW_BRIDGE_PORT: u16 = 47291;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Windows render endpoint ID or Linux sink name. None follows default output.
    Loopback(Option<String>),
    #[cfg(target_os = "linux")]
    ApplicationStream {
        index: u32,
        name: String,
    },
    /// An opaque CPAL device ID. None follows the default audio input.
    Input(Option<String>),
    /// Per-application / per-DAW Windows WASAPI process loopback (Win 10 20348+ / Win 11).
    Process {
        pid: u32,
        name: String,
    },
    /// Local DAW / plugin bridge listening over `audio-ipc` on `127.0.0.1:<port>`.
    DawBridge {
        port: u16,
    },
    Vst3 {
        port: u16,
        id: String,
        sample_rate: u32,
    },
    Demo,
    Silence,
}

impl Source {
    pub fn category(&self) -> SourceCategory {
        match self {
            Self::Loopback(_) => SourceCategory::SystemOutput,
            Self::Input(_) => SourceCategory::AudioInput,
            Self::Process { .. } => SourceCategory::Application,
            #[cfg(target_os = "linux")]
            Self::ApplicationStream { .. } => SourceCategory::Application,
            Self::DawBridge { .. } | Self::Vst3 { .. } => SourceCategory::DawBridge,
            Self::Demo | Self::Silence => SourceCategory::Synthetic,
        }
    }

    pub fn default_os_audio() -> Self {
        if cfg!(any(windows, target_os = "linux")) {
            Self::Loopback(None)
        } else {
            Self::Input(None)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub source: Source,
    pub category: SourceCategory,
    pub channels: Option<u16>,
}

impl Device {
    pub fn new(name: impl Into<String>, source: Source) -> Self {
        let category = source.category();
        Self {
            name: name.into(),
            source,
            category,
            channels: None,
        }
    }

    pub fn with_channels(mut self, channels: u16) -> Self {
        self.channels = Some(channels);
        self
    }
}

pub(crate) fn defaults() -> Vec<Device> {
    vec![
        #[cfg(any(windows, target_os = "linux"))]
        Device::new("Default Output (All OS Audio)", Source::Loopback(None)),
        Device::new("Default Input", Source::Input(None)),
        Device::new(
            format!("DAW Bridge (127.0.0.1:{DEFAULT_DAW_BRIDGE_PORT})"),
            Source::DawBridge {
                port: DEFAULT_DAW_BRIDGE_PORT,
            },
        ),
        Device::new("Demo · Stereo", Source::Demo),
        Device::new("Demo · Silence", Source::Silence),
    ]
}
