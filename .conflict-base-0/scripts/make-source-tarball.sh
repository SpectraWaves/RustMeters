#!/usr/bin/env bash
# make-source-tarball.sh -- create the source tarball used by the distro
# packaging recipes (packaging/arch/PKGBUILD local mode,
# packaging/debian/debian/, packaging/rpm/minimeters-craft.spec).
#
# Usage:
#   scripts/make-source-tarball.sh [--vendor] [--orig] [--out DIR] [--version X]
#
#   --vendor  vendor crates.io dependencies into vendor/ (+ .cargo/config.toml)
#             so the tarball can be built offline, as Fedora/RHEL and Debian
#             archive builds require.
#   --orig    also write the Debian orig-tarball name
#             (minimeters-craft_<version>.orig.tar.gz), used by dpkg-buildpackage
#             with the 3.0 (quilt) source format.
#
# The default tarball is taken from `git archive HEAD`, so uncommitted
# changes are NOT included. Commit first, or export the working tree
# manually if you need a dirty snapshot.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VENDOR=0
ORIG=0
OUT_DIR="$ROOT/dist"
VERSION=""

while [ $# -gt 0 ]; do
  case "$1" in
    --vendor) VENDOR=1; shift ;;
    --orig) ORIG=1; shift ;;
    --out) OUT_DIR="${2:?--out needs a value}"; shift 2 ;;
    --version) VERSION="${2:?--version needs a value}"; shift 2 ;;
    -h|--help) sed -n '1,20p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "error: unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [ -z "$VERSION" ]; then
  if command -v python3 >/dev/null 2>&1; then
    VERSION="$(python3 -c '
import tomllib
with open("Cargo.toml", "rb") as f:
    print(tomllib.load(f)["workspace"]["package"]["version"])
' 2>/dev/null || true)"
  fi
  [ -n "$VERSION" ] || VERSION="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
fi
[ -n "$VERSION" ] || { echo "error: could not determine version" >&2; exit 1; }

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
PREFIX="minimeters-craft-$VERSION"

if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  if [ -n "$(git status --porcelain)" ]; then
    echo "warning: working tree has uncommitted changes;" >&2
    echo "         the tarball will be built from HEAD only." >&2
  fi
else
  echo "error: not a git checkout; git archive needs the repository" >&2
  exit 1
fi

if [ "$VENDOR" -eq 0 ]; then
  OUT="$OUT_DIR/$PREFIX.tar.gz"
  git archive --prefix="$PREFIX/" -o "$OUT" HEAD
  echo "Built $OUT"
else
  WORK="$(mktemp -d)"
  trap 'rm -rf "$WORK"' EXIT
  git archive --prefix="$PREFIX/" HEAD | tar -x -C "$WORK"
  (
    cd "$WORK/$PREFIX"
    cargo vendor vendor > .cargo-config-snippet.toml
    mkdir -p .cargo
    mv .cargo-config-snippet.toml .cargo/config.toml
  )
  OUT="$OUT_DIR/$PREFIX.tar.gz"
  tar --sort=name --owner=0 --group=0 --numeric-owner \
      -C "$WORK" -czf "$OUT" "$PREFIX"
  echo "Built $OUT (crates vendored in vendor/)"
fi

if [ "$ORIG" -eq 1 ]; then
  cp "$OUT_DIR/$PREFIX.tar.gz" "$OUT_DIR/minimeters-craft_${VERSION}.orig.tar.gz"
  echo "Built $OUT_DIR/minimeters-craft_${VERSION}.orig.tar.gz"
fi

# Next steps (see packaging/README.md):
#   Arch:     copy PKGBUILD next to the tarball, makepkg -si
#   Debian:   copy packaging/debian/debian/ to ./debian, dpkg-buildpackage -us -uc
#   RPM:      rpmbuild -bb packaging/rpm/minimeters-craft.spec (SOURCES=dist/)
