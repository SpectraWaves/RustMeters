mod loudness;
mod oscilloscope;
mod vu;

use crate::{AnalysisConfig, Snapshot, snapshot::POINTS};
use dsp_core::{Crossover, Envelope};
use loudness::Loudness;
use oscilloscope::Scope;
use vu::Vu;

pub(crate) struct Extended {
    crossover: Crossover,
    bands: [Envelope; 3],
    vu: Vu,
    scope: Scope,
    loudness: Loudness,
}

fn crossover(rate: u32) -> Result<Crossover, &'static str> {
    Crossover::new(rate, 200., 2500.)
}

impl Extended {
    pub fn new(
        cfg: AnalysisConfig,
        rate: u32,
        channels: u8,
        duration: usize,
    ) -> Result<Self, &'static str> {
        Ok(Self {
            crossover: crossover(rate)?,
            bands: std::array::from_fn(|_| Envelope::new(duration, POINTS)),
            vu: Vu::new(rate, cfg.vu_reference_db),
            scope: Scope::new(rate as usize),
            loudness: Loudness::new(rate, channels)?,
        })
    }

    pub fn reset(&mut self, cfg: AnalysisConfig, rate: u32) -> Result<(), &'static str> {
        self.crossover = crossover(rate)?;
        for band in &mut self.bands {
            band.reset();
        }
        self.vu = Vu::new(rate, cfg.vu_reference_db);
        self.scope.reset();
        self.loudness.reset();
        Ok(())
    }

    pub fn push(&mut self, l: f32, r: f32, sample: f32) -> Result<(), &'static str> {
        for (band, x) in self.bands.iter_mut().zip(self.crossover.push(sample)) {
            band.push(x);
        }
        self.vu.push(sample);
        self.scope.push(sample);
        self.loudness.push(l, r)
    }

    pub fn write(&mut self, snapshot: &mut Snapshot) -> Result<(), &'static str> {
        for (band, dest) in self.bands.iter().zip(&mut snapshot.bands) {
            band.write(dest);
        }
        snapshot.levels.vu = self.vu.value();
        snapshot.levels.triggered = self.scope.write(&mut snapshot.scope);
        self.loudness.write(&mut snapshot.levels)
    }
}
