/// One complete PCM frame. Mono is duplicated into both lanes, with channels = 1.
/// Index counts source frames, including dropped ones. A gap precedes this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Frame {
    pub epoch: u64,
    pub index: u64,
    pub sample_rate: u32,
    pub channels: u8,
    pub left: f32,
    pub right: f32,
    pub gap: bool,
    pub silent: bool,
    /// Capture time on the backend's monotonic clock, when available.
    pub timestamp_ns: Option<u64>,
}

impl Frame {
    pub fn follows(&self, previous: &Self) -> bool {
        !self.gap
            && self.epoch == previous.epoch
            && self.index == previous.index.wrapping_add(1)
            && self.sample_rate == previous.sample_rate
            && self.channels == previous.channels
    }
}
