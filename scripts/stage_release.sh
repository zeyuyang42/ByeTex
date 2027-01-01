#!/usr/bin/env bash
# Pack one release archive: the binary, the skills and every licence text that has
# to travel with it. Both scripts/build_release_local.sh and release.yml use this,
# so the two cannot drift apart.
# Usage: scripts/stage_release.sh <vX.Y.Z> <target triple> [<target dir>]
set -euo pipefail
TAG="$1" TRIPLE="$2" BUILT="${3:-target}"
cd "$(dirname "$0")/.."
NAME="byetex-${TAG}-${TRIPLE}"
STAGE="dist/$NAME"
rm -rf "$STAGE"; mkdir -p "$STAGE"

EXE=byetex
[[ "$TRIPLE" == *windows* ]] && EXE=byetex.exe
cp "$BUILT/$TRIPLE/release/$EXE" "$STAGE/"
# README.md and docs/for-agents.md promise the skills in the archive.
cp -r skills README.md LICENSE-MIT LICENSE-APACHE NOTICE "$STAGE/"
PYTHON=python3; command -v python3 >/dev/null || PYTHON=python
"$PYTHON" scripts/third_party_licenses.py --target "$TRIPLE" \
  --out "$STAGE/THIRD-PARTY-LICENSES.txt"

cd dist
if [[ "$TRIPLE" == *windows* ]]; then
  rm -f "$NAME.zip"
  if command -v 7z >/dev/null; then 7z a "$NAME.zip" "$NAME" >/dev/null; else zip -rq "$NAME.zip" "$NAME"; fi
else
  tar czf "$NAME.tar.gz" "$NAME"
fi
