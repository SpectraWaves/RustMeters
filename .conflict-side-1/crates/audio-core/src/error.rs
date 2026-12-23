#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    #[error("Expected mono or stereo PCM, received {0} channels")]
    Channels(u16),
    #[error("Expected {expected} PCM channels, received {actual}")]
    LayoutMismatch { expected: u8, actual: u8 },
    #[error("Unsupported sample rate {0} Hz")]
    SampleRate(u32),
    #[error("PCM packet contains an incomplete frame")]
    IncompleteFrame,
}
