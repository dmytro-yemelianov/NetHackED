#!/usr/bin/env bash
# Build the clean keyboard-only game for Cloudflare into deploy/cloudflare/dist/.
# Usage: scripts/build-cf.sh   (then: cd deploy/cloudflare && npx wrangler deploy)
set -euo pipefail
cd "$(dirname "$0")/.."

scripts/build-web.sh --release
dist=deploy/cloudflare/dist
rm -rf "$dist"
mkdir -p "$dist"
# The page lives at the site root on Cloudflare, so pkg/ and packs/ are siblings.
sed 's|<meta name="nethacked-base" content="../">|<meta name="nethacked-base" content="./">|' web/play/index.html > "$dist/index.html"
grep -q 'content="./"' "$dist/index.html"
build_id="$(git rev-parse --short HEAD)-$(date -u +%Y%m%d%H%M%S)"
sed -i.bak "s|<meta name=\"nethacked-build\" content=\"dev\">|<meta name=\"nethacked-build\" content=\"$build_id\">|" "$dist/index.html" && rm "$dist/index.html.bak"
grep -q "content=\"$build_id\"" "$dist/index.html"
cp web/play/*.js "$dist/"
cp -R web/pkg "$dist/pkg"
cp -R web/view "$dist/view"
# The handbook is a page of its own beside the game, without its tests.
cp -R web/handbook "$dist/handbook"
rm "$dist/handbook/"*.test.mjs
sed -i.bak "s|<meta name=\"nethacked-build\" content=\"dev\">|<meta name=\"nethacked-build\" content=\"$build_id\">|" "$dist/handbook/index.html" && rm "$dist/handbook/index.html.bak"
grep -q "content=\"$build_id\"" "$dist/handbook/index.html"
rm -f "$dist/pkg/.gitignore" "$dist/pkg/package.json" "$dist/pkg/"*.d.ts
cp -R web/packs "$dist/packs"
cat > "$dist/_headers" <<'HDR'
/*
  X-Content-Type-Options: nosniff
  Referrer-Policy: strict-origin-when-cross-origin
  Content-Security-Policy: default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'
/pkg/*
  Cache-Control: no-cache
/*.js
  Cache-Control: no-cache
/packs/*
  Cache-Control: no-cache
/view/*
  Cache-Control: no-cache
/handbook/*
  Cache-Control: no-cache
HDR
echo "dist: $(du -sh "$dist" | cut -f1) in $dist"
