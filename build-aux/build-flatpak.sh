#!/usr/bin/env bash
# Build the Nanago Flatpak bundle (.flatpak) for a GitHub Release.
#
# Usage:  build-aux/build-flatpak.sh            # release: needs the v<version> git tag
#         build-aux/build-flatpak.sh devel      # builds the Devel manifest from main
#
# Prerequisites: flatpak, flatpak-builder, python3 with aiohttp, PyYAML, tomlkit
# (e.g. `sudo dnf install flatpak-builder python3-aiohttp python3-pyyaml python3-tomlkit`)
# and the Flathub remote (the runtime and SDK come from there).
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
cd "$here"

MODE="${1:-release}"
VER="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
GEN_URL="https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/master/cargo/flatpak-cargo-generator.py"
GEN="build-aux/flatpak-cargo-generator.py"

if [ "$MODE" = devel ]; then
    APP_ID="io.github.TheKeiki.Nanago.Devel"
else
    APP_ID="io.github.TheKeiki.Nanago"
    git rev-parse -q --verify "refs/tags/v${VER}" >/dev/null \
        || { echo "Tag v${VER} not found: commit, then 'git tag v${VER}' first." >&2; exit 1; }
fi
MANIFEST="build-aux/${APP_ID}.json"

echo ">> Regenerating build-aux/cargo-sources.json from Cargo.lock…"
[ -f "$GEN" ] || curl -fsSL -o "$GEN" "$GEN_URL"
python3 "$GEN" Cargo.lock -o build-aux/cargo-sources.json
if ! git diff --quiet -- build-aux/cargo-sources.json 2>/dev/null; then
    echo "   cargo-sources.json changed — commit it before tagging a release." >&2
fi

echo ">> Building ${APP_ID}…"
flatpak-builder --user --install-deps-from=flathub --force-clean \
    --state-dir=flatpak-state --repo=flatpak-repo flatpak-build "$MANIFEST"

OUT="Nanago-${VER}.flatpak"
[ "$MODE" = devel ] && OUT="Nanago-${VER}-devel.flatpak"
echo ">> Bundling ${OUT}…"
flatpak build-bundle flatpak-repo "$OUT" "$APP_ID" \
    --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo

echo ">> Done: ${OUT}"
echo "   Test:  flatpak install --user ${OUT} && flatpak run ${APP_ID}"
