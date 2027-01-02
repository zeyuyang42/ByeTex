#!/usr/bin/env bash
# Build the ByeTex release binaries locally (CI release is unreliable). Reproduces the
# 5 assets from the release.yml matrix from a macOS host, using cargo-zigbuild for the
# Linux-musl + Windows targets. Windows is built as -gnu (not -msvc) via zig, matching
# the v0.3.0 release.
# Usage: scripts/build_release_local.sh v0.5.20 [target triple ...]
# Without triples all five are built. The Apple ones need a Mac; the others build
# anywhere with `cargo zigbuild` (`uv tool install cargo-zigbuild --with ziglang`).
set -euo pipefail
TAG="${1:?usage: build_release_local.sh <vX.Y.Z> [target triple ...]}"
shift
cd "$(dirname "$0")/.."
DIST="$PWD/dist"
rm -rf "$DIST"; mkdir -p "$DIST"

ALL="aarch64-apple-darwin x86_64-apple-darwin \
  x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu"

for triple in ${*:-$ALL}; do
  # zig for cross musl/windows, plain cargo for apple
  build=zigbuild
  [[ "$triple" == *apple* ]] && build=build
  echo "=== building $triple (cargo $build) ==="
  cargo "$build" -p byetex --release --locked --target "$triple"
  scripts/stage_release.sh "$TAG" "$triple" "${CARGO_TARGET_DIR:-target}"
done

( cd "$DIST" && shasum -a 256 $(ls byetex-*.tar.gz byetex-*.zip 2>/dev/null) > SHA256SUMS )
echo "=== artifacts ==="
ls -la "$DIST" | grep -v '^d'
echo "BUILD_OK"
