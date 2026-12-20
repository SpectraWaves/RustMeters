use dsp_core::dbfs;

/// Full-wave rectification. The one-pole average reaches 99% of a step
/// in 300 ms. Scale by π/2 to calibrate to the peak of a sinusoid.
pub(crate) struct Vu {
    average: f64,
    alpha: f64,
    reference_db: f32,
}

impl Vu {
    pub fn new(rate: u32, reference_db: f32) -> Self {
        Self {
            average: 0.,
            alpha: -(0.01_f64.ln() / (0.3 * rate as f64)).exp_m1(),
            reference_db,
        }
    }

    pub fn push(&mut self, sample: f32) {
        self.average += self.alpha * (sample.abs() as f64 - self.average);
        if self.average < 1e-30 {
            self.average = 0.;
        }
    }

    pub fn value(&self) -> f32 {
        dbfs((self.average * std::f64::consts::FRAC_PI_2) as f32) - self.reference_db
    }
}

#[cfg(test)]
mod tests {
    use super::Vu;

    #[test]
    fn step_settling_is_independent_of_sample_rate() {
        for rate in [44100, 48000, 96000] {
            let mut vu = Vu::new(rate, -18.);
            for _ in 0..rate * 3 / 10 {
                vu.push(1.);
            }
            assert!((vu.average - 0.99).abs() < 1e-9);
            for _ in 0..rate * 3 / 10 {
                vu.push(0.);
            }
            assert!((vu.average - 0.0099).abs() < 1e-9);
        }
    }
}
