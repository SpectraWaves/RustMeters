# SIMD and optimization
RustFFT 6.4.1 documents planner dispatch AVX+FMA on compatible x86_64, SSE4.1, and NEON on AArch64. RealFFT forwards feature flags; this differs from MiniMeters public AVX2/SSE2/NEON. Keep planner and runtime dispatch; no distribution-wide target-cpu=native.
## Sequence
1. Remove duplicated FFT, allocations, copy, busy wait and excess render.
2. Precompute window/mapping; contiguous storage; compiler auto-vectorization.
3. Profile window multiplication, magnitude squared, RMS, M/S and decimation.
4. Intrinsics only after evidence, safe wrapper, runtime detection, scalar tails, bounds tests/alignment.
5. Compare scalar vs SIMD with numerical tolerance; no assumed speedup from width alone.
## Bench
Release separate default-feature and scalar builds; cargo tree -e features ensures no re-enable. Same seeded input N/H/Fs/channels, p50/p95/p99 and throughput; cold plan and hot processing separately. Record CPU flags/OS/compiler/target. Denormals/nonfinite test. Scalar compatibility required.
Sources: https://docs.rs/rustfft/6.4.1/rustfft/ ; https://docs.rs/realfft/3.5.1/realfft/ ; https://www.intel.com/content/www/us/en/docs/intrinsics-guide/index.html ; https://arm-software.github.io/acle/neon_intrinsics/advsimd.html
