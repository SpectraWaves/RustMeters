# RustMeters -- RPM packaging for Fedora / RHEL and derivatives
# (Fedora, RHEL, Rocky Linux, AlmaLinux, CentOS Stream, Oracle Linux,
# openSUSE Leap/Tumbleweed).
#
# Build from a source tarball (see scripts/make-source-tarball.sh):
#   rpmbuild -bb packaging/rpm/rustmeters.spec \
#     --define "_sourcedir $PWD/dist" --define "_builddir $PWD/dist/build" ...
# or, more simply, from the tarball in a clean tree:
#   tar xf rustmeters-0.5.3.tar.gz
#   rpmbuild -bb rustmeters-0.5.3/packaging/rpm/rustmeters.spec \
#     -D "_topdir $PWD/rpmbuild"   (after placing the tarball in SOURCES/)
# Fedora/RHEL policy builds are offline: vendor the crates first with
# `cargo vendor` (scripts/make-source-tarball.sh --vendor does this) and
# commit the generated .cargo/config.toml into the tarball.

# The release profile strips debuginfo (strip = "debuginfo" in Cargo.toml),
# so there is no debuginfo to split out. Without this, Fedora's
# find-debuginfo generates an empty debugsourcefiles.list and rpmbuild
# fails with "Empty %files file .../debugsourcefiles.list".
%global debug_package %{nil}

Name:           rustmeters
Version:        0.5.3
Release:        1%{?dist}
Summary:        Native real-time audio metering application

License:        AGPL-3.0-only
URL:            https://github.com/SpectraWaves/rustmeters
# Releases are expected as git tags "v0.5.3" matching Cargo.toml.
Source0:        https://github.com/SpectraWaves/rustmeters/archive/refs/tags/v%{version}/%{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  pkgconf-pkg-config
BuildRequires:  alsa-lib-devel
BuildRequires:  wayland-devel
BuildRequires:  libxkbcommon-devel
BuildRequires:  librsvg2-tools
BuildRequires:  desktop-file-utils

Requires:       alsa-lib
# The Linux monitor capture shells out to pactl/parec (PulseAudio utils)
# and pw-cli/pw-record (PipeWire). They are recommended rather than hard
# requirements so a minimal/headless install can still run the meters with
# a device input; on Fedora/RHEL derivatives PipeWire is the default
# audio server and ships with a normal desktop install.
Recommends:     pulseaudio-utils
Recommends:     pipewire
Recommends:     mesa-vulkan-drivers
Suggests:       sway

%description
Native real-time audio metering application written in Rust. It captures
system output (PipeWire/PulseAudio monitor source) or a device input
(CPAL/ALSA), analyzes audio on the CPU, and renders meters on the GPU
with wgpu.

Features:
- Spectrum (real-time FFT), spectrogram, and waveform
- Vectorscope, oscilloscope, multiband, VU, and loudness (LUFS) meters
- System output and device input sources, switchable at runtime
- Presets and display settings, saved to config files
- Diagnostics for frame rate, audio gaps, and device state

%prep
%autosetup -p1

%build
# Plain cargo keeps this spec portable across Fedora, RHEL derivatives and
# openSUSE. On Fedora, "%{cargo_build}" from rust-packaging-devel is an
# equivalent alternative. --locked keeps the build reproducible.
cargo build --release --locked -p desktop

%check
cargo test --release --locked -p desktop
if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate packaging/linux/rustmeters.desktop
fi

%install
install -D -m 0755 target/release/desktop %{buildroot}%{_bindir}/rustmeters

install -D -m 0644 packaging/linux/rustmeters.desktop \
    %{buildroot}%{_datadir}/applications/rustmeters.desktop
install -D -m 0644 packaging/linux/icons/rustmeters.svg \
    %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/rustmeters.svg
for size in 48 128 256; do \
    if command -v rsvg-convert >/dev/null 2>&1; then \
        mkdir -p %{buildroot}%{_datadir}/icons/hicolor/${size}x${size}/apps; \
        rsvg-convert -w $size -h $size \
            packaging/linux/icons/rustmeters.svg \
            -o %{buildroot}%{_datadir}/icons/hicolor/${size}x${size}/apps/rustmeters.png; \
    fi; \
done
install -D -m 0644 packaging/linux/io.github.SpectraWaves.rustmeters.metainfo.xml \
    %{buildroot}%{_datadir}/metainfo/io.github.SpectraWaves.rustmeters.metainfo.xml

# Example/default configuration (the app embeds the defaults; user
# settings live in ~/.config/RustMeters).
install -D -m 0644 config/default.toml \
    %{buildroot}%{_datadir}/rustmeters/default.toml
install -D -m 0644 config/presets/default.toml \
    %{buildroot}%{_datadir}/rustmeters/presets/default.toml
install -D -m 0644 config/presets/analysis.toml \
    %{buildroot}%{_datadir}/rustmeters/presets/analysis.toml

%files
%license LICENSE
%doc README.md
%{_bindir}/rustmeters
%{_datadir}/applications/rustmeters.desktop
%dir %{_datadir}/icons/hicolor/scalable/apps
%{_datadir}/icons/hicolor/scalable/apps/rustmeters.svg
%{_datadir}/icons/hicolor/48x48/apps/rustmeters.png
%{_datadir}/icons/hicolor/128x128/apps/rustmeters.png
%{_datadir}/icons/hicolor/256x256/apps/rustmeters.png
%{_datadir}/metainfo/io.github.SpectraWaves.rustmeters.metainfo.xml
%{_datadir}/rustmeters/default.toml
%{_datadir}/rustmeters/presets/default.toml
%{_datadir}/rustmeters/presets/analysis.toml

%changelog
* Thu Dec 24 2026 SpectraWaves <spectrawaves@users.noreply.github.com> - 0.5.3-1
- Release v0.5.3: Spectrum Color Bars mode (FFT / Color Bars / Both) with
  opacity and Color Map controls, and a Linux window-icon build fix.

* Thu Dec 24 2026 SpectraWaves <spectrawaves@users.noreply.github.com> - 0.5.2-1
- Release v0.5.2: V-Sync toggle in Studio settings and minibar footer,
  live present-mode switching, and V-Sync persistence in settings.

* Wed Dec 23 2026 SpectraWaves <spectrawaves@users.noreply.github.com> - 0.5.1-1
- Release v0.5.1: Linux Hyprland dock reservation alignment and interactive
  resize fixes, hover Info panel, minibar Updates tab, auto-update pipeline,
  and RustMeters branding.

* Mon Dec 21 2026 SpectraWaves <spectrawaves@users.noreply.github.com> - 0.1.0-1
- Initial RPM packaging for Fedora/RHEL derivatives: binary, desktop entry,
  icon, AppStream metainfo, license and example presets.
- Linux monitor capture uses pactl/parec and pw-cli/pw-record, declared as
  Recommends (pulseaudio-utils, pipewire).
