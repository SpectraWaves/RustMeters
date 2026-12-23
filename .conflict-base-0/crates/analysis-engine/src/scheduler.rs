use crate::{AnalysisConfig, Column, Header, Levels, Snapshot, history::History, meters::Extended};
use audio_core::{Format, Frame};
use dsp_core::{SpectrumDisplay, Stft, dbfs, finite};

/// Synchronous variant for offline tests and profiling. After warming up to a
/// format, all data structures are reused until format/configuration changes.
pub struct Analyzer {
    config: AnalysisConfig,
    stft: Stft,
    display: SpectrumDisplay,
    stereo_stft: [Stft; 2],
    stereo_display: [SpectrumDisplay; 2],
    spectrum: Column,
    last_view: Option<u64>,
    previous: Option<Frame>,
    stream: Option<Stream>,
    pub(crate) snapshot: Snapshot,
    pending_gap: bool,
    sequence: u64,
    generation: u64,
    gaps: u64,
}

struct Stream {
    format: Format,
    history: History,
    extended: Option<Extended>,
}

impl Analyzer {
    pub fn new(config: AnalysisConfig) -> Result<Self, &'static str> {
        config.validate()?;
        Ok(Self {
            config,
            stft: Stft::new(config.fft_size, config.hop_size, config.window)?,
            display: SpectrumDisplay::new(
                config.fft_size / 2 + 1,
                config.attack_ms,
                config.release_ms,
                config.hold_ms,
            ),
            stereo_stft: [
                Stft::new(config.fft_size, config.hop_size, config.window)?,
                Stft::new(config.fft_size, config.hop_size, config.window)?,
            ],
            stereo_display: std::array::from_fn(|_| {
                SpectrumDisplay::new(
                    config.fft_size / 2 + 1,
                    config.attack_ms,
                    config.release_ms,
                    config.hold_ms,
                )
            }),
            spectrum: Column {
                db: Vec::with_capacity(config.fft_size / 2 + 1),
                ..Default::default()
            },
            last_view: None,
            previous: None,
            stream: None,
            snapshot: Snapshot::preallocated(),
            pending_gap: false,
            sequence: 0,
            generation: 0,
            gaps: 0,
        })
    }

    pub fn configure(&mut self, config: AnalysisConfig) -> Result<(), &'static str> {
        let mut next = Self::new(config)?;
        next.sequence = self.sequence;
        next.generation = self.generation;
        next.gaps = self.gaps;
        next.pending_gap = true;
        *self = next;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.previous = None;
        self.pending_gap = true;
    }

    pub fn gaps(&self) -> u64 {
        self.gaps
    }

    fn begin(&mut self, frame: Frame) -> Result<(), &'static str> {
        let format = Format::new(frame.sample_rate, frame.channels.into())
            .map_err(|_| "Invalid source format")?;
        self.generation = self.generation.wrapping_add(1);
        self.pending_gap |= self.previous.is_some() || frame.gap;
        self.gaps += u64::from(self.previous.is_some() || frame.gap);
        self.stft.reset();
        for stft in &mut self.stereo_stft {
            stft.reset();
        }
        for display in &mut self.stereo_display {
            display.reset();
        }
        self.display.reset();
        self.last_view = None;
        self.spectrum.db.clear();
        self.spectrum.header = Header {
            epoch: frame.epoch,
            sequence: self.sequence,
            generation: self.generation,
            sample_rate: frame.sample_rate,
            fft_size: self.config.fft_size,
            hop_size: self.config.hop_size,
            window: self.config.window,
            channel: self.config.channel,
            ..Default::default()
        };
        if let Some(stream) = self.stream.as_mut().filter(|s| s.format == format) {
            stream.history.reset();
            if let Some(ext) = &mut stream.extended {
                ext.reset(self.config, frame.sample_rate)?;
            }
        } else {
            let duration =
                (self.config.waveform_ms as u64 * frame.sample_rate as u64).div_ceil(1000) as usize;
            self.stream = Some(Stream {
                format,
                history: History::new(self.config, duration),
                extended: self
                    .config
                    .extended
                    .then(|| {
                        Extended::new(self.config, frame.sample_rate, frame.channels, duration)
                    })
                    .transpose()?,
            });
        }
        Ok(())
    }

    /// Returns a snapshot only at a full analysis hop. The same FFT data is
    /// used for the spectrum and for each ordered spectrogram column.
    #[inline]
    pub fn push(&mut self, frame: Frame) -> Result<Option<&Snapshot>, &'static str> {
        if self.previous.as_ref().is_none_or(|p| !frame.follows(p)) {
            self.begin(frame)?;
        }
        self.previous = Some(frame);
        let cfg = self.config;
        let l = if frame.silent { 0. } else { finite(frame.left) };
        let r = if frame.channels == 1 || frame.silent {
            l
        } else {
            finite(frame.right)
        };
        let sample = cfg.channel.mix(l, r);
        let stream = self.stream.as_mut().ok_or("Missing stream")?;
        stream.history.push(l, r, sample);
        if let Some(ext) = &mut stream.extended {
            ext.push(l, r, sample)?;
        }

        for (i, value) in [(l + r) * 0.5, (l - r) * 0.5].into_iter().enumerate() {
            if let Some(db) = self.stereo_stft[i].push(value)? {
                self.stereo_display[i]
                    .update(db, 1000. * cfg.hop_size as f32 / frame.sample_rate as f32);
            }
        }
        let Some(db) = self.stft.push(sample)? else {
            return Ok(None);
        };
        self.display
            .update(db, 1000. * cfg.hop_size as f32 / frame.sample_rate as f32);
        self.spectrum.db.clear();
        self.spectrum.db.extend_from_slice(db);
        self.spectrum.header.sequence = self.sequence;
        self.spectrum.header.center_sample = frame
            .index
            .wrapping_add(1)
            .wrapping_sub(cfg.fft_size as u64 / 2);
        self.sequence = self.sequence.wrapping_add(1);
        self.write_view(frame)?;
        self.pending_gap = false;
        Ok(Some(&self.snapshot))
    }

    /// Called once the worker has caught up to an input burst. Publish the
    /// first packet immediately, then refresh time-domain meters at 10 ms
    /// source-time intervals between transforms. No FFT or smoothing here.
    pub(crate) fn preview(&mut self) -> Result<bool, &'static str> {
        let Some(frame) = self.previous else {
            return Ok(false);
        };
        if let Some(last) = self.last_view
            && frame.index.wrapping_sub(last) < u64::from(frame.sample_rate.div_ceil(100))
        {
            return Ok(false);
        }
        self.write_view(frame)?;
        Ok(true)
    }

    fn write_view(&mut self, frame: Frame) -> Result<(), &'static str> {
        let stream = self.stream.as_mut().ok_or("Missing stream")?;
        let (statistics, silent) = stream.history.statistics(self.config.channel);
        let out = &mut self.snapshot;
        out.header = Header {
            latest_sample: frame.index,
            gap: self.pending_gap,
            silent,
            ..self.spectrum.header
        };
        out.raw_db.clear();
        out.smoothed_db.clear();
        out.peak_db.clear();
        out.mid_db.clear();
        out.side_db.clear();
        if !self.spectrum.db.is_empty() {
            out.mid_db
                .extend_from_slice(self.stereo_display[0].smoothed());
            out.side_db
                .extend_from_slice(self.stereo_display[1].smoothed());
            out.raw_db.extend_from_slice(&self.spectrum.db);
            out.smoothed_db.extend_from_slice(self.display.smoothed());
            out.peak_db.extend_from_slice(self.display.peaks());
        }
        out.waveform_frames = stream.history.waveform_frames;
        stream.history.waveform.write(&mut out.waveform);
        out.secondary.clear();
        if let Some((_, env)) = &stream.history.secondary {
            env.write(&mut out.secondary);
        }
        out.levels = Levels {
            peak_db: dbfs(statistics.peak()),
            rms_db: dbfs(statistics.rms()),
            correlation: statistics.correlation(),
            clipped: statistics.clipped,
            ..Levels::default()
        };
        if let Some(ext) = &mut stream.extended {
            ext.write(out)?;
            stream.history.points(&mut out.stereo);
        } else {
            for b in &mut out.bands {
                b.clear();
            }
            out.scope.clear();
            out.stereo.clear();
        }
        self.last_view = Some(frame.index);
        Ok(())
    }
}
