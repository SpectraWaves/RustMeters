use biquad::{Biquad, Coefficients, DirectForm2Transposed, Q_BUTTERWORTH_F64, ToHertz, Type};

type Section = DirectForm2Transposed<f64>;

/// Three-way Linkwitz-Riley crossover. The second-order all-pass compensates
/// the low branch for the phase of the upper LR4 pair.
pub struct Crossover {
    low: [Section; 2],
    upper: [Section; 2],
    phase: Section,
    mid: [Section; 2],
    high: [Section; 2],
}

fn cascade(pair: &mut [Section; 2], input: f64) -> f64 {
    let intermediate = pair[0].run(input);
    pair[1].run(intermediate)
}

impl Crossover {
    pub fn new(rate: u32, lower_hz: f64, upper_hz: f64) -> Result<Self, &'static str> {
        if !(0. < lower_hz && lower_hz < upper_hz && upper_hz < 0.5 * rate as f64) {
            return Err("Cutoffs must satisfy 0 < low < high < Nyquist");
        }
        let section = |kind, hz: f64| {
            Coefficients::<f64>::from_params(kind, (rate as f64).hz(), hz.hz(), Q_BUTTERWORTH_F64)
                .map(Section::new)
                .map_err(|_| "Invalid filter coefficients")
        };
        Ok(Self {
            low: [section(Type::LowPass, lower_hz)?; 2],
            upper: [section(Type::HighPass, lower_hz)?; 2],
            phase: section(Type::AllPass, upper_hz)?,
            mid: [section(Type::LowPass, upper_hz)?; 2],
            high: [section(Type::HighPass, upper_hz)?; 2],
        })
    }

    pub fn push(&mut self, x: f32) -> [f32; 3] {
        let low = self.phase.run(cascade(&mut self.low, x.into()));
        let upper = cascade(&mut self.upper, x.into());
        [
            low as f32,
            cascade(&mut self.mid, upper) as f32,
            cascade(&mut self.high, upper) as f32,
        ]
    }
}
