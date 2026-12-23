use crate::Window;
use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Channel {
    Left,
    Right,
    #[default]
    Mid,
    Side,
    Pan,
}

impl Channel {
    #[inline]
    pub fn mix(self, l: f32, r: f32) -> f32 {
        match self {
            Self::Pan => r.abs() - l.abs(),
            Self::Left => l,
            Self::Right => r,
            Self::Mid => l * 0.5 + r * 0.5,
            Self::Side => l * 0.5 - r * 0.5,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AnalysisConfig {
    pub fft_size: usize,
    pub hop_size: usize,
    pub window: Window,
    pub channel: Channel,
    pub secondary: Option<Channel>,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub hold_ms: f32,
    pub waveform_ms: u32,
    pub extended: bool,
    /// Peak level in dBFS of a sine reading 0 VU at steady state.
    pub vu_reference_db: f32,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self {
            fft_size: 4096,
            hop_size: 1024,
            window: Window::Hann,
            channel: Channel::Mid,
            secondary: None,
            attack_ms: 15.,
            release_ms: 180.,
            hold_ms: 1000.,
            waveform_ms: 1000,
            extended: false,
            vu_reference_db: -18.,
        }
    }
}

impl AnalysisConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        let n = self.fft_size;
        if !(1024..=16384).contains(&n) || !n.is_power_of_two() {
            return Err("FFT size must be a power of two from 1024 to 16384");
        }
        if ![n / 8, n / 4, n / 2, n].contains(&self.hop_size) {
            return Err("Hop must be N/8, N/4, N/2 or N");
        }
        if !(0.0..=5000.).contains(&self.attack_ms)
            || !(0.0..=5000.).contains(&self.release_ms)
            || !(0.0..=10000.).contains(&self.hold_ms)
        {
            return Err("Attack/release must be 0..5000 ms and hold 0..10000 ms");
        }
        if !(10..=10000).contains(&self.waveform_ms) {
            return Err("Waveform duration must be 10..10000 ms");
        }
        if !(-36.0..=0.).contains(&self.vu_reference_db) {
            return Err("VU reference must be -36..0 dBFS");
        }
        Ok(())
    }
}
