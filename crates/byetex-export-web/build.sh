#!/usr/bin/env bash
# Builds the module: ./build.sh <where to put byetex.wasm>
# Needs the wasm32-unknown-unknown target. With wasm-opt (npm package
# `binaryen`) on the path, or in $WASM_OPT, the file gets smaller still.
set -euo pipefail
out=$(realpath "${1:-byetex.wasm}")
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
built=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/byetex_export_web.wasm
opt=${WASM_OPT:-$(command -v wasm-opt || true)}
if [ -n "$opt" ]; then
  "$opt" -Oz --enable-bulk-memory --enable-sign-ext --enable-mutable-globals \
    --enable-nontrapping-float-to-int --enable-multivalue --enable-reference-types \
    --strip-debug --strip-producers "$built" -o "$out"
else
  cp "$built" "$out"
fi
ls -l "$out"
