use crate::FormatError;

/// Validated PCM stream parameters. No resampling or implicit channel downmixing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    sample_rate: u32,
    channels: u8,
}

impl Format {
    pub fn new(sample_rate: u32, channels: u16) -> Result<Self, FormatError> {
        if !(1..=2).contains(&channels) {
            return Err(FormatError::Channels(channels));
        }
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(FormatError::SampleRate(sample_rate));
        }
        Ok(Self {
            sample_rate,
            channels: channels as u8,
        })
    }

    pub fn sample_rate(self) -> u32 {
        self.sample_rate
    }
    pub fn channels(self) -> u8 {
        self.channels
    }

    pub fn frames(self, samples: usize) -> Result<usize, FormatError> {
        let channels = usize::from(self.channels);
        if !samples.is_multiple_of(channels) {
            return Err(FormatError::IncompleteFrame);
        }
        Ok(samples / channels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_channels_rates_and_whole_frames() {
        for fs in [44_100, 48_000, 96_000, 192_000] {
            assert_eq!(Format::new(fs, 1).unwrap().frames(3), Ok(3));
            assert_eq!(Format::new(fs, 2).unwrap().frames(4), Ok(2));
            assert_eq!(
                Format::new(fs, 2).unwrap().frames(3),
                Err(FormatError::IncompleteFrame)
            );
        }
        for channels in [0, 3, 6, 256] {
            assert_eq!(
                Format::new(48_000, channels),
                Err(FormatError::Channels(channels))
            );
        }
        assert_eq!(Format::new(0, 1), Err(FormatError::SampleRate(0)));
    }
}
