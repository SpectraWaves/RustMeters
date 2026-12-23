use std::{
    fs::File,
    io::{self, BufWriter},
    path::Path,
};

use audio_core::Format;
use hound::{SampleFormat, WavSpec, WavWriter};

use crate::{Bridge, bridge::drain};

impl Bridge<()> {
    /// Opt-in local 32-bit float WAV. Never overwrite an existing file. The first
    /// discontinuity closes the recording, preserving the valid contiguous prefix.
    pub fn record_wav(path: impl AsRef<Path>, format: Format, epoch: u64) -> io::Result<Self> {
        let file = File::create_new(path)?;
        let spec = WavSpec {
            channels: format.channels().into(),
            sample_rate: format.sample_rate(),
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        };
        let mut writer = WavWriter::new(BufWriter::new(file), spec).map_err(io::Error::other)?;
        Self::spawn(format, epoch, true, move |rx| {
            let result = drain(rx, |batch| {
                for frame in batch {
                    if frame.gap {
                        return Err(io::Error::other("Recording interrupted by audio gap"));
                    }
                    // Allow headroom for the extensible WAV header and one complete frame.
                    if writer.len() >= (u32::MAX - 128) / 4 {
                        return Err(io::Error::other("WAV file size limit reached"));
                    }
                    writer.write_sample(frame.left).map_err(io::Error::other)?;
                    if frame.channels == 2 {
                        writer.write_sample(frame.right).map_err(io::Error::other)?;
                    }
                }
                Ok(())
            });
            writer.finalize().map_err(io::Error::other)?;
            result
        })
    }
}
