#!/usr/bin/env bash
# Build the first-person view into web/view/: the module of nethacked-view that web/play/fp.js
# loads, with its wasm and its art. The source is cargo's own checkout of `nethacked-scene`, so the
# page's view and the engine's contract are always of one tag (crates/nethacked-agent/Cargo.toml).
# It does nothing when web/view/ is of that commit already.
set -euo pipefail
cd "$(dirname "$0")/.."

manifest=$(cargo metadata --format-version 1 --locked | python3 -c '
import json, sys
print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "nethacked-scene"))')
repo=$(git -C "$(dirname "$manifest")" rev-parse --show-toplevel)
rev=$(git -C "$repo" rev-parse HEAD)
out=$PWD/web/view
if [ "$(cat "$out/REV" 2>/dev/null)" = "$rev" ]; then
  echo "web/view/ is of ${rev:0:7} already"
  exit 0
fi

src=$(mktemp -d)
trap 'rm -rf "$src"' EXIT
git -C "$repo" archive HEAD | tar -x -C "$src"
rm -rf "$out"
mkdir -p "$out"
CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}/view \
  wasm-pack build "$src/crates/nethacked-view-web" --release --target web --out-dir "$out/pkg"
rm -f "$out/pkg/.gitignore"
cp "$src"/web/view/{embed,art,present,size,sound}.js "$out/"
cp -R "$src/web/view/glyphs" "$src/web/view/assets" "$out/"
echo "$rev" > "$out/REV"
echo "web/view/ built from nethacked-view ${rev:0:7}"
