use crate::{CalibratedFft, Window};

/// Collect a complete first window then advance by exactly H source samples.
pub struct Stft {
    history: Vec<f32>,
    cursor: usize,
    remaining: usize,
    hop: usize,
    fft: CalibratedFft,
    db: Vec<f32>,
}

impl Stft {
    pub fn new(size: usize, hop: usize, window: Window) -> Result<Self, &'static str> {
        if hop == 0 || hop > size {
            return Err("Invalid STFT hop");
        }
        let fft = CalibratedFft::new(size, window)?;
        Ok(Self {
            history: vec![0.; size],
            cursor: 0,
            remaining: size,
            hop,
            db: vec![0.; fft.bins()],
            fft,
        })
    }

    pub fn reset(&mut self) {
        self.cursor = 0;
        self.remaining = self.history.len();
    }

    pub fn until_next(&self) -> usize {
        self.remaining
    }

    #[inline]
    pub fn push(&mut self, sample: f32) -> Result<Option<&[f32]>, &'static str> {
        self.history[self.cursor] = sample;
        self.cursor = (self.cursor + 1) & (self.history.len() - 1);
        self.remaining -= 1;
        if self.remaining > 0 {
            return Ok(None);
        }
        self.remaining = self.hop;
        let (head, tail) = self.history.split_at(self.cursor);
        self.fft.analyze(tail, head, &mut self.db)?;
        Ok(Some(&self.db))
    }
}
