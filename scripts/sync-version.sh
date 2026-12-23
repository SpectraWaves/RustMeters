#!/usr/bin/env bash
# sync-version.sh -- sync one release version into workspace manifests and
# packaging files (POSIX/Linux mirror of scripts/sync-version.ps1).
#
# Re-running with the same version is a no-op and leaves Cargo.lock untouched.
# When a Cargo.toml changes, Cargo.lock is refreshed offline for workspace crates.
#
# Usage: scripts/sync-version.sh <X.Y.Z[-prerelease]>
set -euo pipefail

if [ $# -ne 1 ]; then
  echo "usage: $0 <X.Y.Z[-prerelease]>" >&2
  exit 2
fi

VERSION="$1"
if ! printf '%s' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'; then
  echo "error: invalid version '$VERSION' (expected X.Y.Z with optional -prerelease suffix)" >&2
  exit 1
fi

CORE="${VERSION%%-*}"
VERSION_INFO="${CORE}.0"
ARCH_VERSION="${VERSION//-/_}"
RPM_VERSION="${VERSION//-/\~}"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CARGO_CHANGED=0

replace_file() {
  local path="$1"
  local label="$2"
  local is_cargo="$3"
  local script="$4"

  if [ ! -f "$path" ]; then
    echo "error: missing $label file: $path" >&2
    exit 1
  fi
  local tmp
  tmp="$(mktemp)"
  sed -E "$script" "$path" > "$tmp"
  if [ "$(sha256sum < "$path")" != "$(sha256sum < "$tmp")" ]; then
    cp "$tmp" "$path"
    echo "$path: $label -> $VERSION"
    if [ "$is_cargo" = "1" ]; then
      CARGO_CHANGED=1
    fi
  else
    echo "$path: $label already at $VERSION"
  fi
  rm -f "$tmp"
}

replace_file "$ROOT/Cargo.toml" "workspace version and internal deps" 1 \
  "/^\[workspace\.package\]/,/^\[/{s/^(version = )\"[^\"]*\"/\1\"${VERSION}\"/}; s/^([[:space:]]*[A-Za-z0-9_-]+[[:space:]]*=[[:space:]]*\{[[:space:]]*version[[:space:]]*=[[:space:]]*)\"[^\"]*\"(,[[:space:]]*path[[:space:]]*=[[:space:]]*\"[^\"]*\")/\1\"${VERSION}\"\2/"

for rel in crates/vst3-plugin/Cargo.toml crates/plugin-bridge/Cargo.toml; do
  replace_file "$ROOT/$rel" "$rel internal deps" 1 \
    "s/^([[:space:]]*[A-Za-z0-9_-]+[[:space:]]*=[[:space:]]*\{[[:space:]]*version[[:space:]]*=[[:space:]]*)\"[^\"]*\"(,[[:space:]]*path[[:space:]]*=[[:space:]]*\"[^\"]*\")/\1\"${VERSION}\"\2/"
done

replace_file "$ROOT/packaging/windows/rustmeters.iss" "Inno Setup version" 0 \
  "s/^(#define MyAppVersion )\"[^\"]*\"/\1\"${VERSION}\"/; s/^(VersionInfoVersion=)[0-9][0-9A-Za-z.-]*/\1${VERSION_INFO}/"

replace_file "$ROOT/packaging/arch/PKGBUILD" "PKGBUILD pkgver" 0 \
  "s/^(pkgver=)[0-9][0-9A-Za-z._]*/\1${ARCH_VERSION}/"

replace_file "$ROOT/packaging/rpm/rustmeters.spec" "RPM Version" 0 \
  "s/^(Version:[[:space:]]+)[0-9][0-9A-Za-z.~]*/\1${RPM_VERSION}/"

if [ "$CARGO_CHANGED" -eq 1 ]; then
  echo "==> cargo update --workspace --offline"
  (cd "$ROOT" && cargo update --workspace --offline)
fi
