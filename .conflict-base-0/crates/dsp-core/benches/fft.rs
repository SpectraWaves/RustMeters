mod common;
use common::{measure, seeded};
use dsp_core::{CalibratedFft, Window};
use std::hint::black_box;

fn main() {
    println!(
        "target={}-{} SIMD dispatch enabled={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        cfg!(feature = "simd")
    );
    #[cfg(target_arch = "x86_64")]
    println!(
        "avx={} fma={} sse4.1={}",
        is_x86_feature_detected!("avx"),
        is_x86_feature_detected!("fma"),
        is_x86_feature_detected!("sse4.1")
    );
    for n in [1024, 2048, 4096, 8192, 16384] {
        let input = seeded(n);
        measure("plan+window", n, 64, || {
            black_box(CalibratedFft::new(n, Window::Hann).unwrap());
        });
        let mut plan = CalibratedFft::new(n, Window::Hann).unwrap();
        let mut db = vec![0.; plan.bins()];
        measure("FFT+calibration", n, 1000, || {
            plan.analyze(black_box(&input), &[], &mut db).unwrap();
            black_box(&db);
        });
    }
}
