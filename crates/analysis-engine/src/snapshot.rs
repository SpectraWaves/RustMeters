use crate::{Channel, Window};

/// The first FFT after a discontinuity carries `gap`. During low-latency
/// previews, sequence and center_sample still describe the last full FFT.
/// They have no spectral meaning during warmup when the bin arrays are empty.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Header {
    pub epoch: u64,
    pub sequence: u64,
    pub generation: u64,
    pub center_sample: u64,
    /// Most recent source frame included in the time-domain meters.
    pub latest_sample: u64,
    pub sample_rate: u32,
    pub fft_size: usize,
    pub hop_size: usize,
    pub channel: Channel,
    pub window: Window,
    pub gap: bool,
    pub silent: bool,
}

/// dBFS peak and RMS use the selected channel's trailing N samples, or the
/// available contiguous samples while filling the first window.
/// Correlation, clipping, loudness and true peak use the original channels.
/// None indicates warm-up, silence/undefined or a disabled meter.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Levels {
    pub peak_db: f32,
    pub rms_db: f32,
    pub correlation: Option<f32>,
    pub momentary_lufs: Option<f32>,
    pub short_term_lufs: Option<f32>,
    pub integrated_lufs: Option<f32>,
    /// dBTP, maximum since reset.
    pub true_peak_db: Option<f32>,
    /// Loudness range in LU.
    pub lra: Option<f32>,
    /// dB relative to the configured VU reference.
    pub vu: f32,
    pub clipped: bool,
    pub triggered: bool,
}

#[derive(Default, Debug, Clone)]
pub struct Column {
    pub header: Header,
    /// One-sided calibrated peak dBFS, DC through Nyquist.
    pub db: Vec<f32>,
}

pub(crate) const MAX_BINS: usize = 16384 / 2 + 1;
pub(crate) const POINTS: usize = 2048;

#[derive(Default, Debug, Clone)]
pub struct Snapshot {
    pub header: Header,
    pub raw_db: Vec<f32>,
    pub smoothed_db: Vec<f32>,
    pub peak_db: Vec<f32>,
    pub mid_db: Vec<f32>,
    pub side_db: Vec<f32>,
    /// Source frames available on the waveform time axis, capped at the
    /// configured duration. The first views after a reset may be shorter.
    pub waveform_frames: u32,
    /// Oldest first, [minimum, maximum] in linear full-scale units.
    pub waveform: Vec<[f32; 2]>,
    pub secondary: Vec<[f32; 2]>,
    /// Low, mid and high envelopes, in the same units as waveform.
    pub bands: [Vec<[f32; 2]>; 3],
    pub scope: Vec<f32>,
    /// Original [left, right] in linear full-scale units.
    pub stereo: Vec<[f32; 2]>,
    pub levels: Levels,
}

impl Snapshot {
    pub fn preallocated() -> Self {
        Self {
            raw_db: Vec::with_capacity(MAX_BINS),
            smoothed_db: Vec::with_capacity(MAX_BINS),
            peak_db: Vec::with_capacity(MAX_BINS),
            mid_db: Vec::with_capacity(MAX_BINS),
            side_db: Vec::with_capacity(MAX_BINS),
            waveform: Vec::with_capacity(POINTS),
            secondary: Vec::with_capacity(POINTS),
            bands: std::array::from_fn(|_| Vec::with_capacity(POINTS)),
            scope: Vec::with_capacity(POINTS),
            stereo: Vec::with_capacity(POINTS),
            ..Default::default()
        }
    }
}
