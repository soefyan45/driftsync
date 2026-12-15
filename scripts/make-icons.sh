#!/usr/bin/env bash
# Rebuild the app icon PNGs from src-tauri/icons/icon.svg and icon-small.svg.
# ImageMagick's SVG renderer ignores gradients, so the deep-sea tile is drawn here
# and the white artwork (the SVG without its background) is composed on top.
set -euo pipefail

dir="$(cd "$(dirname "$0")/../src-tauri/icons" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# Gradient tile: #1D5FB8 -> #123F86 (55%) -> #081C3F, rounded like rx=36 of 160.
convert -size 1024x563 gradient:'#1D5FB8'-'#123F86' "$tmp/g1.png"
convert -size 1024x461 gradient:'#123F86'-'#081C3F' "$tmp/g2.png"
convert "$tmp/g1.png" "$tmp/g2.png" -append "$tmp/bg.png"
convert -size 1024x1024 xc:black -fill white -draw "roundrectangle 0,0 1023,1023 230,230" "$tmp/mask.png"
convert "$tmp/bg.png" "$tmp/mask.png" -alpha off -compose CopyOpacity -composite PNG32:"$tmp/tile.png"

for v in "" "-small"; do
  # Drop the <defs> and background <rect>; keep only the white artwork.
  sed -e '/<defs>/,/<\/defs>/d' -e '/<rect width="160" height="160"/d' "$dir/icon$v.svg" >"$tmp/art$v.svg"
  convert -background none -density 600 "$tmp/art$v.svg" -resize 1024x1024 PNG32:"$tmp/art$v.png"
  convert "$tmp/tile.png" "$tmp/art$v.png" -compose over -composite PNG32:"$tmp/logo$v.png"
done

convert "$tmp/logo.png" -resize 512x512 PNG32:"$dir/icon.png"
convert "$tmp/logo.png" -resize 256x256 PNG32:"$dir/128x128@2x.png"
convert "$tmp/logo.png" -resize 128x128 PNG32:"$dir/128x128.png"
convert "$tmp/logo-small.png" -resize 32x32 PNG32:"$dir/32x32.png"
# Tray icon base (raw 64x64 RGBA, embedded by src-tauri/src/tray.rs; the status badge is drawn there).
convert "$tmp/logo-small.png" -resize 64x64 -depth 8 RGBA:"$dir/tray-base.rgba"
echo "icons written to $dir"
