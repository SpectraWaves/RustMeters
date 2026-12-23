use crate::Levels;
use dsp_core::dbfs;
use ebur128::{EbuR128, Mode};

/// Histogram mode bounds integrated and LRA storage independently of uptime.
/// Feed all samples, but query the multi-second windows at 10 Hz.
pub(crate) struct Loudness {
    ebu: EbuR128,
    interleaved: Vec<f32>,
    frames: u64,
    next_read: u64,
    values: Levels,
}

fn valid(value: Result<f64, ebur128::Error>) -> Option<f32> {
    value.ok().map(|x| x as f32).filter(|x| x.is_finite())
}

impl Loudness {
    pub fn new(rate: u32, channels: u8) -> Result<Self, &'static str> {
        let ebu = EbuR128::new(
            channels.into(),
            rate,
            Mode::I | Mode::S | Mode::LRA | Mode::TRUE_PEAK | Mode::HISTOGRAM,
        )
        .map_err(|_| "Invalid EBU format")?;
        Ok(Self {
            ebu,
            interleaved: Vec::with_capacity(512),
            frames: 0,
            next_read: 0,
            values: Levels::default(),
        })
    }

    pub fn reset(&mut self) {
        self.ebu.reset();
        self.interleaved.clear();
        self.frames = 0;
        self.next_read = 0;
        self.values = Levels::default();
    }

    pub fn push(&mut self, l: f32, r: f32) -> Result<(), &'static str> {
        self.interleaved.push(l);
        if self.ebu.channels() == 2 {
            self.interleaved.push(r);
        }
        self.frames += 1;
        if self.interleaved.len() >= 512 {
            self.flush()?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), &'static str> {
        if !self.interleaved.is_empty() {
            self.ebu
                .add_frames_f32(&self.interleaved)
                .map_err(|_| "EBU rejected PCM")?;
            self.interleaved.clear();
        }
        Ok(())
    }

    pub fn write(&mut self, out: &mut Levels) -> Result<(), &'static str> {
        self.flush()?;
        let rate = self.ebu.rate() as u64;
        if self.frames >= self.next_read {
            let interval = (rate + 5) / 10;
            self.next_read = (self.frames / interval + 1) * interval;
            if self.frames >= 4 * interval {
                self.values.momentary_lufs = valid(self.ebu.loudness_momentary());
                self.values.integrated_lufs = valid(self.ebu.loudness_global());
            }
            if self.frames >= rate * 3 {
                self.values.short_term_lufs = valid(self.ebu.loudness_shortterm());
                self.values.lra = valid(self.ebu.loudness_range());
            }
        }
        out.momentary_lufs = self.values.momentary_lufs;
        out.short_term_lufs = self.values.short_term_lufs;
        out.integrated_lufs = self.values.integrated_lufs;
        out.lra = self.values.lra;
        out.true_peak_db = (0..self.ebu.channels())
            .filter_map(|c| valid(self.ebu.true_peak(c)))
            .reduce(f32::max)
            .map(dbfs);
        Ok(())
    }
}
