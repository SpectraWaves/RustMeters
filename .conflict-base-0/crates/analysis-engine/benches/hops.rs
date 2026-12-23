//! CPU-04 synthetic stereo DSP load. Set METER_BENCH_HOPS to change the
//! number of measured hops per configuration, METER_BENCH_EXTENDED=1 for M4.
use analysis_engine::{AnalysisConfig, Analyzer};
use audio_core::Frame;
use std::{hint::black_box, time::Instant};

fn run(rate: u32, n: usize, hop: usize, extended: bool, count: usize) {
    let config = AnalysisConfig {
        fft_size: n,
        hop_size: hop,
        extended,
        ..Default::default()
    };
    let mut analyzer = Analyzer::new(config).unwrap();
    let mut state = 0x9287_04c1_u32;
    let mut sample = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        state as i32 as f32 / 2147483648.
    };
    let source: Vec<_> = (0..65536)
        .map(|_| Frame {
            sample_rate: rate,
            channels: 2,
            left: sample(),
            right: sample(),
            ..Default::default()
        })
        .collect();
    let mut index = 0;
    let mut process = |samples: usize| {
        for _ in 0..samples {
            let mut frame = source[index as usize & 65535];
            frame.index = index;
            index += 1;
            black_box(analyzer.push(frame).unwrap());
        }
    };
    process(n + hop * 32);
    let mut times = Vec::with_capacity(count);
    for _ in 0..count {
        let start = Instant::now();
        process(hop);
        times.push(start.elapsed().as_nanos() as f64 / 1000.);
    }
    times.sort_unstable_by(f64::total_cmp);
    let pct = |q: usize| times[(count * q).div_ceil(100) - 1];
    let goal = 500000. * hop as f64 / rate as f64;
    println!(
        "{rate},{n},{hop},{extended},{count},{:.2},{:.2},{:.2},{:.2},{}",
        pct(50),
        pct(95),
        pct(99),
        goal,
        pct(99) < goal
    );
}

fn main() {
    println!("rate,fft,hop,extended,count,p50_us,p95_us,p99_us,half_hop_us,under_budget");
    if cfg!(debug_assertions) {
        run(48000, 4096, 1024, false, 16);
        return;
    }
    let count = std::env::var("METER_BENCH_HOPS")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(256)
        .clamp(1, 1_000_000);
    let extended = std::env::var("METER_BENCH_EXTENDED").as_deref() == Ok("1");
    for rate in [44100, 48000, 96000, 192000] {
        for n in [1024, 4096, 8192, 16384] {
            for divisor in [2, 4, 8] {
                run(rate, n, n / divisor, extended, count);
            }
        }
    }
}
