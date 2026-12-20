use crate::{Window, dbfs, finite};
use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex32};
use std::sync::Arc;

/// All planning, window sums and allocation happen once per configuration.
/// Reuse the complex FFT for amplitude and power spectral density.
pub struct CalibratedFft {
    plan: Arc<dyn RealToComplex<f32>>,
    input: Vec<f32>,
    bins: Vec<Complex32>,
    scratch: Vec<Complex32>,
    window: Vec<f32>,
    inv_sum: f32,
    sum_squares: f64,
}

impl CalibratedFft {
    pub fn new(size: usize, window: Window) -> Result<Self, &'static str> {
        if !(4..=16384).contains(&size) || !size.is_power_of_two() {
            return Err("FFT length must be a power of two in 4..=16384");
        }
        let plan = RealFftPlanner::<f32>::new().plan_fft_forward(size);
        let window: Vec<_> = (0..size).map(|i| window.coefficient(i, size)).collect();
        Ok(Self {
            input: plan.make_input_vec(),
            bins: plan.make_output_vec(),
            scratch: plan.make_scratch_vec(),
            plan,
            inv_sum: (1. / window.iter().map(|&x| x as f64).sum::<f64>()) as f32,
            sum_squares: window.iter().map(|&x| (x as f64).powi(2)).sum(),
            window,
        })
    }

    pub fn bins(&self) -> usize {
        self.bins.len()
    }

    /// The two slices are the tail and head of a circular buffer, oldest first.
    pub fn analyze(
        &mut self,
        tail: &[f32],
        head: &[f32],
        db: &mut [f32],
    ) -> Result<(), &'static str> {
        if tail.len() + head.len() != self.input.len() || db.len() != self.bins.len() {
            return Err("Incompatible FFT input or output length");
        }
        let (a, b) = self.input.split_at_mut(tail.len());
        a.copy_from_slice(tail);
        b.copy_from_slice(head);
        for (x, w) in self.input.iter_mut().zip(&self.window) {
            *x = finite(*x) * w;
        }
        self.plan
            .process_with_scratch(&mut self.input, &mut self.bins, &mut self.scratch)
            .map_err(|_| "FFT failed")?;
        for (k, (value, output)) in self.bins.iter().zip(db).enumerate() {
            let scale = if k == 0 || k + 1 == self.bins() {
                self.inv_sum
            } else {
                2. * self.inv_sum
            };
            *output = dbfs(value.norm_sqr().sqrt() * scale);
        }
        Ok(())
    }

    /// One-sided FS²/Hz, normalized using window energy rather than coherent gain.
    pub fn psd(&self, sample_rate: u32, output: &mut [f64]) -> Result<(), &'static str> {
        if sample_rate == 0 || output.len() != self.bins() {
            return Err("Invalid sample rate or PSD output length");
        }
        for (k, (value, output)) in self.bins.iter().zip(output).enumerate() {
            let sided = if k == 0 || k + 1 == self.bins() {
                1.
            } else {
                2.
            };
            *output = sided * ((value.re as f64).powi(2) + (value.im as f64).powi(2))
                / (sample_rate as f64 * self.sum_squares);
        }
        Ok(())
    }
}
