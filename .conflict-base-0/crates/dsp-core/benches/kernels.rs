mod common;
use common::{measure, seeded};
use dsp_core::{Envelope, SpectrumDisplay, Statistics};
use std::hint::black_box;

fn main() {
    let n = 4096;
    let input = seeded(n);
    let mut envelope = Envelope::new(48000, 2048);
    measure("envelope", n, 1000, || {
        for &x in black_box(&input) {
            envelope.push(x);
        }
        black_box(&envelope);
    });
    measure("peak+rms+correlation", n, 1000, || {
        let mut stats = Statistics::default();
        for &x in black_box(&input) {
            stats.push(x, x, -x);
        }
        black_box((stats.rms(), stats.peak(), stats.correlation()));
    });
    let mut display = SpectrumDisplay::new(n, 15., 180., 1000.);
    measure("smoothing+hold", n, 1000, || {
        display.update(black_box(&input), 1000. * 1024. / 48000.);
        black_box(display.peaks());
    });
}
