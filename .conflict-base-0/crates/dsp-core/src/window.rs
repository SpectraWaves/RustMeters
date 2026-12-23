use serde::{Deserialize, Serialize};

/// Periodic coefficients for spectral analysis (denominator N, not N-1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Window {
    #[default]
    Hann,
    BlackmanHarris,
}

impl Window {
    pub fn coefficient(self, index: usize, size: usize) -> f32 {
        let phase = std::f64::consts::TAU * index as f64 / size as f64;
        let value = match self {
            Self::Hann => 0.5 - 0.5 * phase.cos(),
            Self::BlackmanHarris => {
                0.35875 - 0.48829 * phase.cos() + 0.14128 * (2. * phase).cos()
                    - 0.01168 * (3. * phase).cos()
            }
        };
        value as f32
    }
}
