#!/bin/bash
# 离线生成 macOS / Windows 图标及窗口标志。仅需 rustc、ImageMagick 和 iconutil。
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p resources
tmp=$(mktemp -d resources/.icon.XXXXXX)
trap 'rm -rf "$tmp"' EXIT

rustc --edition 2021 -O scripts/draw-icon.rs -o "$tmp/draw-icon"
(
  cd "$tmp"
  ./draw-icon
  opt=(-size 3072x3072 -depth 8 -filter Lanczos -define png:exclude-chunks=date,time)
  source='v2lite: original artwork rendered from scripts/draw-icon.rs'
  magick "${opt[@]}" rgba:icon.rgba -set comment "$source" -resize 1024x1024 PNG32:AppIcon-1024.png
  magick "${opt[@]}" rgba:mark.rgba -set comment "$source" -trim +repage -resize 126x126 \
    -background none -gravity center -extent 128x128 PNG32:brand.png

  mkdir AppIcon.iconset
  for s in 16 32 128 256 512; do
    for scale in 1 2; do
      suffix=''
      if [[ $scale == 2 ]]; then suffix='@2x'; fi
      magick AppIcon-1024.png -filter Lanczos -resize "$((s * scale))x" \
        -define png:exclude-chunks=date,time "PNG32:AppIcon.iconset/icon_${s}x${s}${suffix}.png"
    done
  done
  iconutil -c icns AppIcon.iconset -o AppIcon.icns
  magick AppIcon-1024.png -define icon:auto-resize=256,128,96,64,48,40,32,24,20,16 AppIcon.ico
)
for file in AppIcon-1024.png AppIcon.icns AppIcon.ico brand.png; do
  mv "$tmp/$file" "resources/$file"
  echo "[icon] resources/$file"
done
