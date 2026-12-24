# RustMeters - Rust Audio Meter

Native real-time audio metering application for Windows, written in Rust. It captures system output (WASAPI loopback) or a device input (CPAL), analyzes audio on the CPU, and renders meters on the GPU with wgpu.

## Features

- Spectrum (real-time FFT), spectrogram, and waveform
- Vectorscope, oscilloscope, multiband, VU, and loudness (LUFS) meters
- System output and device input sources, switchable at runtime
- Presets and display settings, saved to config files
- Diagnostics for frame rate, audio gaps, and device state

## Requirements

- Windows x86_64
- Linux x86_64
- Rust, using the toolchain pinned in `rust-toolchain.toml`

## Build and run

```powershell
cargo build --locked --release -p desktop
.\target\release\desktop.exe
```

Or use the scripts in `scripts/` (`build.ps1`, `test.ps1`, `benchmark.ps1`).

## Windows installer (Inno Setup)

An Inno Setup script is provided at `packaging/windows/rustmeters.iss`.
Build the Windows binary first, then compile the installer
(requires [Inno Setup 6](https://jrsoftware.org/isinfo.php)):

```powershell
.\scripts\build.ps1            # builds target\release\desktop.exe
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" packaging\windows\rustmeters.iss
# or both steps at once (locates ISCC.exe automatically):
.\scripts\build.ps1 -Installer
```

Output: `dist\RustMeters-0.5.3-setup.exe`. The installed executable
is named `RustMeters.exe`. Without Inno Setup, `scripts\build.ps1 -Package`
still produces the portable `.zip` archive via `packaging\windows\package.ps1`.

## Linux packages

Native packages can be built for all three major distro families
(Arch `.pkg.tar.zst`, Debian/Ubuntu `.deb`, Fedora/RHEL `.rpm`) with one
script, from an already compiled binary:

```bash
cargo build --release --locked -p desktop
scripts/package-linux.sh --format all   # artifacts in dist/
```

From-source distro recipes are in `packaging/` (`arch/PKGBUILD`,
`debian/debian/`, `rpm/rustmeters.spec`) — see
`packaging/README.md` for per-distro build/install instructions.

## Updating

Windows builds check GitHub Releases for a newer version on startup
(download in the background, restart to install; portable and Inno
installs are both handled). Disable with `--no-update-check` or the
toggle in Settings. Linux builds update through the distro package
manager (`apt`/`dnf`/`pacman`) as usual.

## Project structure

- `apps/desktop` — desktop executable
- `crates/audio-core` — audio format and frame types
- `crates/audio-capture` — WASAPI loopback and CPAL input
- `crates/dsp-core` — FFT/STFT and DSP
- `crates/analysis-engine` — analysis pipeline and meters
- `crates/render-engine` — wgpu rendering and WGSL shaders
- `crates/ui-framework` — egui interface
- `crates/app-config` — configuration and presets
- `crates/audio-ipc`, `crates/plugin-bridge` — optional, reserved for later milestones

## Documentation

- `docs/architecture/` — engine design
- `docs/research/` — DSP, FFT, capture, and rendering research
- `docs/dependencies/` — library catalog, compatibility, and license audit
- `docs/benchmarks/` — benchmark plans and gates

## License

Copyright (C) 2026 SpectraWaves.

This project is licensed under the **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)**. See [LICENSE](LICENSE) for the full license text.
