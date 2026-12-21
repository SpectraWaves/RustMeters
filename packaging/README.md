# Linux Packaging — Minimeters Craft

This repository can now produce native packages for the three major distro
families (source recipes + a binary package builder):

| Family | Derivative distros (examples) | Source recipe | Binary package |
|---|---|---|---|
| **Arch** (`.pkg.tar.zst`) | Arch, Manjaro, Garuda, EndeavourOS, CachyOS, Artix | [`arch/PKGBUILD`](arch/PKGBUILD) (+ `.SRCINFO`) | `scripts/package-linux.sh --format arch` |
| **Debian** (`.deb`) | Debian, Ubuntu, Linux Mint, Pop!_OS, Kali, PureOS, elementary OS | [`debian/debian/`](debian/debian/) (`control`, `rules`, `changelog`, `copyright`) | `scripts/package-linux.sh --format deb` |
| **RPM** (`.rpm`) | Fedora, RHEL, Rocky Linux, AlmaLinux, CentOS Stream, Oracle Linux, openSUSE | [`rpm/minimeters-craft.spec`](rpm/minimeters-craft.spec) | `scripts/package-linux.sh --format rpm` |

For releases, the AUR, or distro repositories use the **source recipes**;
for quick distribution from an already compiled binary use the
**binary script**.

---

## Package contents (identical in every format)

```
/usr/bin/minimeters-craft
/usr/share/applications/minimeters-craft.desktop
/usr/share/metainfo/io.github.SpectraWaves.minimeters-craft.metainfo.xml
/usr/share/icons/hicolor/scalable/apps/minimeters-craft.svg
/usr/share/icons/hicolor/{48x48,128x128,256x256}/apps/minimeters-craft.png   (when rsvg-convert/convert is available)
/usr/share/doc/minimeters-craft/{LICENSE,README.md}        (script-built .deb/.rpm/.pkg; source-built .rpm uses the standard %license/%doc locations)
/usr/share/minimeters-craft/default.toml
/usr/share/minimeters-craft/presets/{default,analysis}.toml
```

Notes:

- The binary crate is named `desktop`; the package installs it as
  **`minimeters-craft`** in `/usr/bin` (which is also what the `.desktop`
  file launches).
- The files in `/usr/share/minimeters-craft/` are example presets only.
  The application defaults are embedded in the binary
  (`config/default.toml`), and user settings are stored in
  `$XDG_CONFIG_HOME/RustAudioMeter` (`~/.config/RustAudioMeter`).
- Core runtime dependencies (from the ELF): `glibc` + `libgcc_s` +
  `libasound` (ALSA via CPAL) + (Wayland/XKB, loaded dynamically).
- Linux monitor capture shells out to external tools, hence recommended:
  `pactl`/`parec` (package `pulseaudio-utils`, also shipped by
  PipeWire-Pulse) and `pw-cli`/`pw-record` (package `pipewire`), plus a
  Vulkan driver (`mesa-vulkan-drivers` / `vulkan-icd-loader`) for wgpu,
  and `sway` (`swaymsg`) specifically for the window-dock reservation on
  Sway. Without those, device input (ALSA/CPAL) still works; monitor
  sources simply find no device.

Shared assets live in [`linux/`](linux/): `minimeters-craft.desktop`,
`io.github.SpectraWaves.minimeters-craft.metainfo.xml` (AppStream), and
`icons/minimeters-craft.svg`. Every source recipe and the binary script
use the same files, so desktop integration is consistent across distros.

---

## Quick path: binary packages from an existing binary

```bash
# build first (or use --skip-build if target/release/desktop already exists)
cargo build --release --locked -p desktop

# every format whose tools are available on this machine:
scripts/package-linux.sh --format all        # -> dist/*.pkg.tar.zst, dist/*.deb, dist/*.rpm

# or a single format:
scripts/package-linux.sh --format arch       # needs makepkg (Arch host), cannot run as root
scripts/package-linux.sh --format deb        # .deb can be built on any host (ar(1) fallback when dpkg-deb is absent)
scripts/package-linux.sh --format rpm        # needs rpmbuild
```

Other options: `--binary PATH`, `--skip-build`, `--version X.Y.Z`,
`--release N`, `--out DIR`, `--arch x86_64|aarch64`.
The version is taken automatically from `workspace.package.version` in
`Cargo.toml`.

Install the result:

```bash
# Arch and derivatives
sudo pacman -U dist/minimeters-craft-*-x86_64.pkg.tar.zst

# Debian/Ubuntu and derivatives (apt resolves Recommends from the repositories)
sudo apt install ./dist/minimeters-craft_*_amd64.deb
# or without apt: sudo dpkg -i dist/minimeters-craft_*_amd64.deb

# Fedora/RHEL and derivatives
sudo dnf install ./dist/minimeters-craft-*.x86_64.rpm
```

> A binary package built on one distro autodetects its ELF dependencies
> on that build machine. For Fedora/RHEL, Arch, etc. it is best to build
> on the target distro (or use the source recipes) so the minimum glibc
> version matches.

---

## Arch and derivatives — from source (PKGBUILD)

Requires: `base-devel cargo rust pkgconf alsa-lib wayland libxkbcommon librsvg git`
(`makepkg -si` installs the entries in `depends`/`makedepends` when using `-s`).

```bash
# 1) from the git tag v0.1.0 (once the release is tagged):
cp packaging/arch/PKGBUILD /tmp/build-minimeters-craft/
cd /tmp/build-minimeters-craft
makepkg -si            # makepkg must not be run as root

# 2) or from a local source tarball (no tag):
scripts/make-source-tarball.sh
mkdir -p /tmp/pkg && tar xf dist/minimeters-craft-0.1.0.tar.gz -C /tmp/pkg
# in the working copy of the PKGBUILD, change source= to
#   source=("$pkgname-$pkgver.tar.gz")  and sha256sums to the file's hash,
# then run makepkg -si in the directory containing PKGBUILD + tarball.
```

[`arch/.SRCINFO`](arch/.SRCINFO) is generated with
`makepkg --printsrcinfo > .SRCINFO` (for the AUR); regenerate it after
changing the PKGBUILD.

## Debian and derivatives — from source (source package)

Requires Debian **trixie/Sid** (or the latest Ubuntu; bookworm's `rustc`
is too old for edition 2024 — on bookworm use rustup according to
`rust-toolchain.toml`):

```bash
sudo apt install build-essential debhelper cargo rustc pkg-config \
    libasound2-dev libwayland-dev libxkbcommon-dev librsvg2-bin
```

```bash
# source tarball + the .orig.tar.gz name for the 3.0 (quilt) format;
# --vendor makes the build offline (cargo vendor), as Debian archive policy requires:
scripts/make-source-tarball.sh --vendor --orig

mkdir -p ~/build && cd ~/build
tar xf ~/path/to/repo/dist/minimeters-craft_0.1.0.orig.tar.gz
cd minimeters-craft-0.1.0
cp -r ~/path/to/repo/packaging/debian/debian ./debian
dpkg-buildpackage -us -uc        # binary package -> ../minimeters-craft_0.1.0-1_amd64.deb
sudo dpkg -i ../minimeters-craft_0.1.0-1_amd64.deb
```

Library `Depends` are resolved by debhelper from `${shlibs:Depends}`
(`libc6`, `libasound2t64`/`libasound2`, ...), so the same recipe works
from bookworm through trixie and derivatives without edits.

## Fedora/RHEL and derivatives — from source (RPM spec)

Requires (Fedora/Rocky/Alma/CentOS — all use `dnf`):

```bash
sudo dnf install rpm-build cargo rust pkgconf-pkgconfig alsa-lib-devel \
    wayland-devel libxkbcommon-devel librsvg2-tools desktop-file-utils
```

```bash
# tarball + vendored crates so the build works offline (Fedora/RHEL policy):
scripts/make-source-tarball.sh --vendor

mkdir -p ~/rpmbuild/SOURCES
cp dist/minimeters-craft-0.1.0.tar.gz ~/rpmbuild/SOURCES/
rpmbuild -bb packaging/rpm/minimeters-craft.spec

sudo dnf install ~/rpmbuild/RPMS/$(uname -m)/minimeters-craft-*.rpm
```

On openSUSE (`zypper`) the BuildRequires name for rsvg-convert is
`librsvg-tools`; this spec intentionally uses the Fedora/RHEL name.

---

## CI

The [.github/workflows/linux-packaging.yml](../.github/workflows/linux-packaging.yml)
workflow verifies all three paths above in `archlinux`, `debian:trixie`,
`fedora`, and `ubuntu` (for `.deb`) containers, then uploads the packages
as artifacts.

## Before uploading to a distro repository/AUR (maintainer checklist)

1. Keep the version in sync in four places: `Cargo.toml`
   (`workspace.package.version`) → `packaging/arch/PKGBUILD` (`pkgver`),
   `packaging/rpm/minimeters-craft.spec` (`Version`),
   `packaging/debian/debian/changelog`.
2. Create the git tag `vX.Y.Z` (the PKGBUILD and spec point at it).
3. Replace the maintainer placeholder
   `SpectraWaves <spectrawaves@users.noreply.github.com>` with the real
   maintainer name/email in the `PKGBUILD`, `debian/control`+`changelog`,
   and the spec `%changelog`; also adjust the `Copyright` entry in
   `debian/copyright`.
4. Regenerate `.SRCINFO` after changing the PKGBUILD.
5. Update changelog dates (Debian & RPM) using the formats
   `Day, DD Mon YYYY HH:MM:SS +ZZZZ` (Debian) / `* Dow Mon DD YYYY` (RPM).
6. For the official Debian/Fedora archives, use the `--vendor` tarball
   and follow each distro's vendoring policy (per-crate license files
   are carried along in `vendor/`).
