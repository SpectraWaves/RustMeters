#!/usr/bin/env bash
# package-linux.sh -- build native binary packages for Minimeters Craft.
#
# Builds, from an already compiled `desktop` binary, any combination of:
#   arch  .pkg.tar.zst   (Arch Linux + derivatives: Manjaro, Garuda,
#                         EndeavourOS, CachyOS, ...)          via makepkg
#   deb   .deb           (Debian + derivatives: Ubuntu, Linux Mint,
#                         Pop!_OS, Kali, PureOS, ...)         via dpkg-deb,
#                         or a manual ar(1) archive when dpkg-deb is absent
#                         (so a .deb can be built on any host)
#   rpm   .rpm           (Fedora / RHEL + derivatives: Rocky Linux,
#                         AlmaLinux, CentOS Stream, Oracle Linux,
#                         openSUSE)                           via rpmbuild
#
# For from-source distro packaging use instead:
#   packaging/arch/PKGBUILD                  (makepkg -si)
#   packaging/debian/debian/                 (dpkg-buildpackage)
#   packaging/rpm/minimeters-craft.spec      (rpmbuild -bb)
# See packaging/README.md for full instructions per distro family.
#
# Usage:
#   scripts/package-linux.sh [--format arch|deb|rpm|all]
#                            [--binary PATH] [--skip-build]
#                            [--version X.Y.Z] [--release N]
#                            [--arch x86_64|aarch64] [--out DIR]
#
# Default binary: ${CARGO_TARGET_DIR:-target}/release/desktop
# Default output: dist/
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

FORMAT="all"
BINARY=""
SKIP_BUILD=0
VERSION=""
RELEASE="1"
ARCH_OVERRIDE=""
OUT_DIR="$ROOT/dist"

while [ $# -gt 0 ]; do
  case "$1" in
    --format) FORMAT="${2:?--format needs a value}"; shift 2 ;;
    --binary) BINARY="${2:?--binary needs a value}"; shift 2 ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    --version) VERSION="${2:?--version needs a value}"; shift 2 ;;
    --release) RELEASE="${2:?--release needs a value}"; shift 2 ;;
    --arch) ARCH_OVERRIDE="${2:?--arch needs a value}"; shift 2 ;;
    --out) OUT_DIR="${2:?--out needs a value}"; shift 2 ;;
    -h|--help)
      sed -n '1,45p' "$0" | sed 's/^# \{0,1\}//'
      exit 0 ;;
    *) echo "error: unknown argument: $1" >&2; exit 2 ;;
  esac
done

case "$FORMAT" in arch|deb|rpm|all) ;; *)
  echo "error: --format must be arch, deb, rpm or all (got: $FORMAT)" >&2
  exit 2 ;;
esac

# --- version + architecture --------------------------------------------------
if [ -z "$VERSION" ]; then
  if command -v python3 >/dev/null 2>&1; then
    VERSION="$(python3 -c '
import tomllib
with open("Cargo.toml", "rb") as f:
    print(tomllib.load(f)["workspace"]["package"]["version"])
' 2>/dev/null || true)"
  fi
  if [ -z "$VERSION" ]; then
    VERSION="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
  fi
fi
[ -n "$VERSION" ] || { echo "error: could not determine version from Cargo.toml" >&2; exit 1; }

HOST_ARCH="$(uname -m)"
PKG_ARCH="${ARCH_OVERRIDE:-$HOST_ARCH}"
case "$PKG_ARCH" in
  x86_64|amd64) DEB_ARCH="amd64"; RPM_ARCH="x86_64" ;;
  aarch64|arm64) DEB_ARCH="arm64"; RPM_ARCH="aarch64" ;;
  *) DEB_ARCH="$PKG_ARCH"; RPM_ARCH="$PKG_ARCH" ;;
esac

# --- binary ------------------------------------------------------------------
if [ -z "$BINARY" ]; then
  BINARY="${CARGO_TARGET_DIR:-$ROOT/target}/release/desktop"
fi

if [ "$SKIP_BUILD" -ne 1 ]; then
  echo "==> cargo build --release --locked -p desktop"
  cargo build --release --locked -p desktop
fi

if [ ! -x "$BINARY" ]; then
  echo "error: binary not found or not executable: $BINARY" >&2
  echo "       build it first (cargo build --release --locked -p desktop)" >&2
  echo "       or pass --binary PATH / drop --skip-build" >&2
  exit 1
fi
BINARY="$(cd "$(dirname "$BINARY")" && pwd)/$(basename "$BINARY")"

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# --- staging tree (mirrors the final install layout) -------------------------
STAGE="$WORK/stage"
mkdir -p "$STAGE"

install -Dm755 "$BINARY" "$STAGE/usr/bin/minimeters-craft"
install -Dm644 packaging/linux/minimeters-craft.desktop \
  "$STAGE/usr/share/applications/minimeters-craft.desktop"
install -Dm644 packaging/linux/io.github.SpectraWaves.minimeters-craft.metainfo.xml \
  "$STAGE/usr/share/metainfo/io.github.SpectraWaves.minimeters-craft.metainfo.xml"
install -Dm644 packaging/linux/icons/minimeters-craft.svg \
  "$STAGE/usr/share/icons/hicolor/scalable/apps/minimeters-craft.svg"

# PNG icons are generated when a converter is available; the scalable SVG
# above is always installed, and each builder drops missing sizes.
for size in 48 128 256; do
  png="$STAGE/usr/share/icons/hicolor/${size}x${size}/apps/minimeters-craft.png"
  mkdir -p "$(dirname "$png")"
  if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w "$size" -h "$size" \
      packaging/linux/icons/minimeters-craft.svg -o "$png"
  elif command -v convert >/dev/null 2>&1; then
    convert -background none -resize "${size}x${size}" \
      packaging/linux/icons/minimeters-craft.svg "$png"
  else
    rmdir "$(dirname "$png")" 2>/dev/null || true
  fi
done

install -Dm644 LICENSE "$STAGE/usr/share/doc/minimeters-craft/LICENSE"
install -Dm644 README.md "$STAGE/usr/share/doc/minimeters-craft/README.md"
install -Dm644 config/default.toml \
  "$STAGE/usr/share/minimeters-craft/default.toml"
install -Dm644 config/presets/default.toml \
  "$STAGE/usr/share/minimeters-craft/presets/default.toml"
install -Dm644 config/presets/analysis.toml \
  "$STAGE/usr/share/minimeters-craft/presets/analysis.toml"

have_png() { [ -f "$STAGE/usr/share/icons/hicolor/$1x$1/apps/minimeters-craft.png" ]; }

# --- Debian (.deb) -----------------------------------------------------------
build_deb() {
  local name="minimeters-craft_${VERSION}-${RELEASE}_${DEB_ARCH}.deb"
  local out="$OUT_DIR/$name"
  local debroot="$WORK/debroot"
  rm -rf "$debroot"
  mkdir -p "$debroot"
  cp -a "$STAGE/." "$debroot/"

  local installed_size
  installed_size="$(du -sk "$STAGE" | cut -f1)"

  mkdir -p "$debroot/DEBIAN"
  cat > "$debroot/DEBIAN/control" <<EOF
Package: minimeters-craft
Version: ${VERSION}-${RELEASE}
Section: sound
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: SpectraWaves <spectrawaves@users.noreply.github.com>
Installed-Size: ${installed_size}
Depends: libc6 (>= 2.34), libgcc-s1, libasound2t64 | libasound2
Recommends: pulseaudio-utils, pipewire, mesa-vulkan-drivers
Suggests: sway
Homepage: https://github.com/SpectraWaves/minimeters-craft
Description: real-time audio metering application
 Minimeters Craft is a native real-time audio metering application written
 in Rust. It captures system output (PipeWire/PulseAudio monitor source) or
 a device input (CPAL/ALSA), analyzes audio on the CPU, and renders meters
 on the GPU with wgpu.
 .
 Features: spectrum (real-time FFT), spectrogram, waveform, vectorscope,
 oscilloscope, multiband, VU and loudness (LUFS) meters; runtime-switchable
 system-output / device-input sources; presets and diagnostics.
 .
 pulseaudio-utils (pactl/parec) and pipewire (pw-cli/pw-record) are
 recommended because the Linux monitor capture shells out to them.
EOF

  # md5sums for the data files (format required by dpkg).
  (cd "$debroot" && find . -type f ! -path './DEBIAN/*' -printf '%P\n' \
     | LC_ALL=C sort \
     | while IFS= read -r f; do md5sum "$f"; done) \
    > "$debroot/DEBIAN/md5sums"

  if command -v dpkg-deb >/dev/null 2>&1; then
    dpkg-deb --root-owner-group --build "$debroot" "$out"
  else
    # Fallback that works on hosts without dpkg (Arch, Fedora, ...):
    # a .deb is an ar archive: debian-binary, control.tar.gz, data.tar.gz.
    echo "==> dpkg-deb not found, assembling .deb with ar(1)"
    local ardir="$WORK/ar"
    mkdir -p "$ardir"
    printf '2.0\n' > "$ardir/debian-binary"
    (cd "$debroot/DEBIAN" && tar --sort=name --owner=0 --group=0 \
       --numeric-owner -cf - ./control ./md5sums | gzip -n > "$ardir/control.tar.gz")
    (cd "$STAGE" && tar --sort=name --owner=0 --group=0 \
       --numeric-owner -cf - . | gzip -n > "$ardir/data.tar.gz")
    rm -f "$out"
    (cd "$ardir" && ar -Dqc "$out" debian-binary control.tar.gz data.tar.gz)
  fi
  echo "Built $out"
}

# --- RPM (.rpm) --------------------------------------------------------------
build_rpm() {
  command -v rpmbuild >/dev/null 2>&1 || {
    echo "error: rpmbuild not found (install 'rpm-build' / 'rpm') for --format rpm" >&2
    return 1
  }
  local top="$WORK/rpmbuild"
  mkdir -p "$top"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}

  (cd "$STAGE" && tar --sort=name --owner=0 --group=0 --numeric-owner \
     -czf "$top/SOURCES/minimeters-craft-stage.tar.gz" .)

  local spec="$WORK/minimeters-craft.spec"
  sed -e "s/@VERSION@/$VERSION/g" -e "s/@RELEASE@/$RELEASE/g" \
      -e "s/x86_64/$RPM_ARCH/g" \
      packaging/rpm/minimeters-craft-bin.spec.in > "$spec"
  # Drop %files lines for PNG sizes the converter could not produce.
  local size
  for size in 48 128 256; do
    have_png "$size" || sed -i "/${size}x${size}/d" "$spec"
  done

  # _dbpath inside the temp topdir keeps rpmbuild quiet on hosts that have
  # no RPM database (e.g. Arch/CachyOS); harmless on Fedora/RHEL hosts.
  mkdir -p "$top/rpmdb"
  rpmbuild --define "_topdir $top" --define "_dbpath $top/rpmdb" -bb "$spec" || return 1
  local built
  # RPM may append a distribution suffix to Release, such as .fc45.
  built="$(find "$top/RPMS" -type f \
    \( -name "minimeters-craft-${VERSION}-${RELEASE}.$RPM_ARCH.rpm" \
       -o -name "minimeters-craft-${VERSION}-${RELEASE}.*.$RPM_ARCH.rpm" \) -print -quit)"
  [ -n "$built" ] || { echo "error: rpmbuild produced no package" >&2; return 1; }
  cp "$built" "$OUT_DIR/"
  echo "Built $OUT_DIR/$(basename "$built")"
}

# --- Arch (.pkg.tar.*) -------------------------------------------------------
build_arch() {
  command -v makepkg >/dev/null 2>&1 || {
    echo "error: makepkg not found (Arch hosts only) for --format arch" >&2
    return 1
  }
  if [ "$(id -u)" -eq 0 ]; then
    echo "error: makepkg refuses to run as root." >&2
    echo "       Re-run as a regular user, or use --format deb/rpm." >&2
    return 1
  fi
  local dir="$WORK/archpkg"
  mkdir -p "$dir"
  cp -a "$STAGE" "$dir/stage"

  cat > "$dir/PKGBUILD" <<EOF
# Generated by scripts/package-linux.sh from the prebuilt binary.
# For a from-source Arch package use packaging/arch/PKGBUILD instead.
pkgname=minimeters-craft
pkgver=$VERSION
pkgrel=$RELEASE
pkgdesc="Native real-time audio metering: spectrum, waveform, VU and loudness (LUFS)"
arch=('$PKG_ARCH')
url="https://github.com/SpectraWaves/minimeters-craft"
license=('Apache-2.0')
depends=('glibc' 'gcc-libs' 'alsa-lib' 'wayland' 'libxkbcommon')
optdepends=('pulseaudio: pactl/parec for PulseAudio and PipeWire-Pulse monitor capture'
            'pipewire: pw-cli/pw-record for native PipeWire monitor capture'
            'vulkan-icd-loader: Vulkan loader used by wgpu'
            'mesa-vulkan-drivers: software/typical Vulkan ICD for wgpu'
            'sway: swaymsg support for the window-dock reservation on Sway')
source=()
options=(!debug)
package() {
  cp -a "\$startdir/stage/." "\$pkgdir/"
}
EOF
  # PNG sizes missing from the stage are simply not shipped on Arch
  # (the scalable SVG icon is always present).

  (cd "$dir" && makepkg -f --noconfirm --nodeps --nocheck)
  local built
  built="$(find "$dir" -maxdepth 1 -name 'minimeters-craft-*.pkg.tar.*' | head -n1)"
  [ -n "$built" ] || { echo "error: makepkg produced no package" >&2; return 1; }
  cp "$built" "$OUT_DIR/"
  echo "Built $OUT_DIR/$(basename "$built")"
}

# --- driver ------------------------------------------------------------------
failures=0
built_any=0

run_format() {
  case "$1" in
    deb) build_deb ;;
    rpm) build_rpm ;;
    arch) build_arch ;;
  esac
}

if [ "$FORMAT" = "all" ]; then
  for f in arch deb rpm; do
    echo "==> format: $f (minimeters-craft $VERSION-$RELEASE, $PKG_ARCH)"
    # Tools for a given family may be absent on this host; skip those
    # instead of failing the whole run.
    case "$f" in
      arch) command -v makepkg >/dev/null 2>&1 && [ "$(id -u)" -ne 0 ] || {
              echo "    skipped: makepkg unavailable or running as root"; continue; } ;;
      rpm)  command -v rpmbuild >/dev/null 2>&1 || {
              echo "    skipped: rpmbuild unavailable"; continue; } ;;
    esac
    if run_format "$f"; then built_any=1; else failures=$((failures+1)); fi
  done
  [ "$built_any" -eq 1 ] || { echo "error: no package could be built on this host" >&2; exit 1; }
else
  echo "==> format: $FORMAT (minimeters-craft $VERSION-$RELEASE, $PKG_ARCH)"
  run_format "$FORMAT" || failures=$((failures+1))
fi

[ "$failures" -eq 0 ] || { echo "error: $failures format(s) failed to build" >&2; exit 1; }
echo "Packages in $OUT_DIR:"
ls -1 "$OUT_DIR"/minimeters-craft_*.* "$OUT_DIR"/minimeters-craft-*.rpm \
      "$OUT_DIR"/minimeters-craft-*.pkg.tar.* 2>/dev/null || ls -1 "$OUT_DIR"
