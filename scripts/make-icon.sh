#!/bin/bash
# 生成 App 图标：液态玻璃——环境色场上的玻璃开关（开态）。产出 resources/AppIcon.icns。
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p resources
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# 底：暮紫 → 海青斜向渐变
magick -size 1500x1500 gradient:'#7A66F5-#2FB8A8' -rotate -35 -crop 1024x1024+238+238 +repage "$tmp/base.png"
# 左下暖杏光晕
magick -size 1024x1024 xc:none -fill '#F2A45BB0' -draw 'ellipse 180,940 340,340 0,360' -blur 0x130 "$tmp/glow.png"
magick "$tmp/base.png" "$tmp/glow.png" -compose Screen -composite "$tmp/bg.png"

# 玻璃开关（开态）：白玻璃轨道 + 青绿→紫蓝液态填充 + 右位白玻璃旋钮
magick -size 1024x1024 gradient:'#12A98C-#4B4EE7' -rotate 90 "$tmp/grad.png"
magick -size 1024x1024 xc:none -fill white -draw 'roundrectangle 200,392 824,632 120,120' "$tmp/fillmask.png"
magick "$tmp/grad.png" -alpha set "$tmp/fillmask.png" -compose DstIn -composite "$tmp/fill.png"
magick -size 1024x1024 radial-gradient:'#FFFFFF55-#FFFFFFF2' "$tmp/knobgrad.png"
magick -size 1024x1024 xc:none -fill white -draw 'circle 672,512 672,620' "$tmp/knobmask.png"
magick "$tmp/knobgrad.png" -alpha set "$tmp/knobmask.png" -compose DstIn -composite "$tmp/knob.png"

magick "$tmp/bg.png" \
  \( -size 1024x1024 xc:none -fill '#FFFFFFD9' -draw 'roundrectangle 176,368 848,656 144,144' \) -compose over -composite \
  "$tmp/fill.png" -compose over -composite \
  "$tmp/knob.png" -compose over -composite \
  "$tmp/layer.png"

# 圆角遮罩（macOS 图标曲率 ≈ 22.37%）
magick -size 1024x1024 xc:none -fill white -draw 'roundrectangle 0,0 1023,1023 229,229' "$tmp/mask.png"
magick "$tmp/layer.png" "$tmp/mask.png" -compose DstIn -composite "$tmp/icon-1024.png"

# iconset
mkdir -p "$tmp/AppIcon.iconset"
for s in 16 32 128 256 512; do
  magick "$tmp/icon-1024.png" -resize ${s}x${s} "$tmp/AppIcon.iconset/icon_${s}x${s}.png"
  magick "$tmp/icon-1024.png" -resize $((s * 2))x$((s * 2)) "$tmp/AppIcon.iconset/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$tmp/AppIcon.iconset" -o resources/AppIcon.icns
cp "$tmp/icon-1024.png" resources/AppIcon-1024.png
echo "[icon] resources/AppIcon.icns"
