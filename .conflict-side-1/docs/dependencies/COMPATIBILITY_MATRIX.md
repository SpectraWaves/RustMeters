# Compatibility matrix & dependency spike
**Status:** documentation-derived, NOT compiled. Establish Windows x86_64-pc-windows-msvc MVP baseline with current stable rustc, then pin exact known-good toolchain; no claim of compatibility from version metadata alone.

| Component | Candidate set / evidence | Gate |
|---|---|---|
| UI renderer | egui-wgpu 0.38.1 declares wgpu ^30.0 and winit ^0.30.13 (optional) | direct renderer uses same resolved versions; cargo tree -d |
| UI input | egui-winit 0.38.1, egui same family | check manifest actual dependency on winit and feature flags; smoke event routing |
| GPU | wgpu 30.0.0 declared MSRV 1.87 | full graph may require higher; probe DX12 and Vulkan |
| CPAL | 0.18.2 declared MSRV 1.85 | negotiate supported input config; Windows hardware test |
| WASAPI | 0.28.0 docs MSRV 1.85; examples/tests may need 1.88 | test shared loopback events, device handling |
| RealFFT | 3.5.1 docs MSRV 1.61; uses RustFFT | verify resolved RustFFT version; scratch/no allocations; SIMD flags |
| rtrb | 0.4.1 | compile and test full/empty/gap |
| biquad/ebur128 | 0.6.0/0.1.11 | M4 feature gate, validate against fixtures |

## Proposed Cargo baseline (not a runnable manifest)
    [workspace]
    resolver = "3"
    members = ["apps/desktop", "crates/*"]

    [workspace.package]
    edition = "2024"

    [workspace.dependencies]
    cpal = "0.18.2"
    wasapi = "0.28.0"
    rtrb = "0.4.1"
    realfft = "3.5.1"
    wgpu = "30.0"
    winit = "0.30.13"
    egui = "0.38.1"
    egui-wgpu = "0.38.1"
    egui-winit = "0.38.1"
    bytemuck = { version = "1.25", features = ["derive"] }
    biquad = "0.6"
    ebur128 = "0.1.11"

Workspace defines shared versions; use dependencies only in relevant crates. WASAPI in target-specific cfg(windows). Members glob is a draft; create package manifests before check. Toolchain pin follows graph resolution; Cargo.lock committed for app. Choose features based on actual crate manifests, not copy old snippets.

## M0 acceptance commands (run after scaffold exists)
    rustc -Vv
    cargo metadata --format-version 1
    cargo tree -d
    cargo tree -e features
    cargo check --workspace --all-targets --target x86_64-pc-windows-msvc
    cargo test --workspace --target x86_64-pc-windows-msvc
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all -- --check
    cargo deny check
    cargo audit

Not all-features blindly on mutually-exclusive platform features. Resolve duplicate graphics API versions, target-specific native libs, feature unification, Rust MSRV; run actual native Windows hardware smoke, not just CI compile.

## Platform matrix
| Platform | Capture | GPU | Validation |
|---|---|---|---|
| Windows x64 | WASAPI loopback, CPAL | DX12, Vulkan candidate | planned MVP |
| Linux x64/arm64 | PipeWire + CPAL | Vulkan/GLES candidate | future, check deps Wayland/X11 |
| macOS Apple Silicon | Core Audio taps + CPAL | Metal candidate | future verify permissions |
Cross-platform capture and window behavior not guaranteed.

Sources:
https://docs.rs/crate/egui-wgpu/0.38.1
https://docs.rs/crate/egui-winit/0.38.1
https://docs.rs/crate/wgpu/30.0.0/source/Cargo.toml
https://docs.rs/crate/cpal/0.18.2
https://docs.rs/crate/wasapi/0.28.0
https://docs.rs/crate/realfft/3.5.1
