use std::time::Instant;

pub fn seeded(n: usize) -> Vec<f32> {
    let mut rng = 0xa7f215_u32;
    (0..n)
        .map(|_| {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            rng as i32 as f32 / 2147483648.
        })
        .collect()
}

pub fn measure(name: &str, n: usize, count: usize, mut kernel: impl FnMut()) {
    for _ in 0..32 {
        kernel();
    }
    let mut elapsed = Vec::with_capacity(count);
    for _ in 0..count {
        let start = Instant::now();
        kernel();
        elapsed.push(start.elapsed().as_nanos() as u64);
    }
    elapsed.sort_unstable();
    let percentile = |pct: usize| elapsed[(count * pct).div_ceil(100) - 1];
    let rate = 1e9 * count as f64 / elapsed.iter().sum::<u64>() as f64;
    println!(
        "{name} n={n} runs={count} p50={}ns p95={}ns p99={}ns throughput={rate:.2}/s",
        percentile(50),
        percentile(95),
        percentile(99)
    );
}
