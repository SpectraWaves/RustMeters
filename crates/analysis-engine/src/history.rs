use crate::{AnalysisConfig, Channel, snapshot::POINTS};
use dsp_core::{Envelope, Statistics};

/// Keep L/R even for an M/S transform. Cancellation must not hide clipping,
/// bias correlation or make actual signal look like device silence.
pub(crate) struct History {
    stereo: Vec<[f32; 2]>,
    cursor: usize,
    filled: usize,
    duration: u32,
    pub waveform_frames: u32,
    pub waveform: Envelope,
}

impl History {
    pub fn new(config: AnalysisConfig, duration: usize) -> Self {
        Self {
            stereo: vec![[0., 0.]; config.fft_size],
            cursor: 0,
            filled: 0,
            duration: duration as u32,
            waveform_frames: 0,
            waveform: Envelope::new(duration, POINTS),
        }
    }

    pub fn reset(&mut self) {
        // Partial previews must never read samples from the preceding epoch.
        self.cursor = 0;
        self.filled = 0;
        self.waveform_frames = 0;
        self.waveform.reset();
    }

    #[inline]
    pub fn push(&mut self, l: f32, r: f32, sample: f32) {
        self.stereo[self.cursor] = [l, r];
        self.cursor = (self.cursor + 1) & (self.stereo.len() - 1);
        self.filled = (self.filled + 1).min(self.stereo.len());
        self.waveform_frames = (self.waveform_frames + 1).min(self.duration);
        self.waveform.push(sample);
    }

    pub fn statistics(&self, channel: Channel) -> (Statistics, bool) {
        let mut stats = Statistics::default();
        let mut silent = true;
        for &[l, r] in &self.stereo[..self.filled] {
            silent &= l == 0. && r == 0.;
            stats.push(channel.mix(l, r), l, r);
        }
        (stats, silent)
    }

    pub fn points(&self, out: &mut Vec<[f32; 2]>) {
        out.clear();
        let start = self.filled.saturating_sub(POINTS);
        let (head, tail) = self.stereo[..self.filled].split_at(self.cursor);
        out.extend(tail.iter().chain(head).skip(start).copied());
    }
}
