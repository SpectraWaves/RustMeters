/// Streaming, bounded min/max decimation. Bucket boundaries are integer
/// multiples of duration / columns, avoiding drift for fractional widths.
pub struct Envelope {
    history: Vec<[f32; 2]>,
    cursor: usize,
    filled: usize,
    accumulator: [f32; 2],
    duration: usize,
    phase: usize,
}

impl Envelope {
    pub fn new(duration_frames: usize, max_columns: usize) -> Self {
        assert!(duration_frames > 0 && max_columns > 0);
        Self {
            history: vec![[0., 0.]; max_columns.min(duration_frames)],
            cursor: 0,
            filled: 0,
            duration: duration_frames,
            phase: 0,
            accumulator: [f32::INFINITY, f32::NEG_INFINITY],
        }
    }

    pub fn reset(&mut self) {
        self.filled = 0;
        self.cursor = 0;
        self.phase = 0;
        self.accumulator = [f32::INFINITY, f32::NEG_INFINITY];
    }

    #[inline]
    pub fn push(&mut self, value: f32) {
        self.accumulator[0] = self.accumulator[0].min(value);
        self.accumulator[1] = self.accumulator[1].max(value);
        self.phase += self.history.len();
        if self.phase >= self.duration {
            self.phase -= self.duration;
            self.history[self.cursor] = self.accumulator;
            self.cursor = (self.cursor + 1) % self.history.len();
            self.filled = (self.filled + 1).min(self.history.len());
            self.accumulator = [f32::INFINITY, f32::NEG_INFINITY];
        }
    }

    pub fn write(&self, dest: &mut Vec<[f32; 2]>) {
        dest.clear();
        let partial = self.accumulator[0].is_finite();
        let count = self.filled.min(self.history.len() - usize::from(partial));
        let first = (self.cursor + self.history.len() - count) % self.history.len();
        let tail = count.min(self.history.len() - first);
        dest.extend_from_slice(&self.history[first..first + tail]);
        dest.extend_from_slice(&self.history[..count - tail]);
        if partial {
            dest.push(self.accumulator);
        }
    }
}
