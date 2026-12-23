/// The numeric floor protects logarithms only. Display gain/range is independent.
pub const DB_FLOOR: f32 = -240.;

#[inline]
pub fn dbfs(amplitude: f32) -> f32 {
    if amplitude.is_finite() {
        amplitude.abs().max(1e-12).log10() * 20.
    } else {
        DB_FLOOR
    }
}

#[inline]
pub fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0. }
}

/// Sums in f64 retain accuracy on long windows and very small signals.
#[derive(Clone, Copy, Default)]
pub struct Statistics {
    count: u64,
    peak: f32,
    squares: f64,
    ll: f64,
    rr: f64,
    lr: f64,
    pub clipped: bool,
}

impl Statistics {
    #[inline]
    pub fn push(&mut self, sample: f32, left: f32, right: f32) {
        self.count += 1;
        self.peak = self.peak.max(sample.abs());
        self.squares += (sample as f64).powi(2);
        let (l, r) = (left as f64, right as f64);
        self.ll += l * l;
        self.rr += r * r;
        self.lr += l * r;
        self.clipped |= left.abs() >= 1. || right.abs() >= 1.;
    }

    pub fn peak(&self) -> f32 {
        self.peak
    }

    pub fn rms(&self) -> f32 {
        (self.squares / self.count.max(1) as f64).sqrt() as f32
    }

    pub fn correlation(&self) -> Option<f32> {
        let energy = (self.ll * self.rr).sqrt();
        (energy > 0.).then(|| (self.lr / energy).clamp(-1., 1.) as f32)
    }
}
