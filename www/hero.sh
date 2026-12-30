#!/bin/sh
# Makes img/hero.webp and img/og.png: the window in two themes, cut along a diagonal. It needs ImageMagick and JetBrains Mono.
set -eu
cd "$(dirname "$0")"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
PRODIGEE_SHOTS="$T" cargo test --release --manifest-path ../Cargo.toml -p prodigee --no-default-features --test gallery window -- --ignored
W=2600; H=1800; TOP=2250; FOOT=1400
magick -size ${W}x$H xc:black -fill white -draw "polygon 0,0 $TOP,0 $FOOT,$H 0,$H" "$T/left.png"
magick "$T/window_aphelion.png" "$T/window_walnut.png" "$T/left.png" -composite -stroke '#f5a623' -strokewidth 5 -draw "line $TOP,0 $FOOT,$H" "$T/both.png"
magick "$T/both.png" \( -size ${W}x$H xc:black -fill white -draw "roundrectangle 0,0 $((W - 1)),$((H - 1)) 26,26" \) -alpha off -compose CopyOpacity -composite "$T/hero.png"
magick "$T/hero.png" -resize 2400x -quality 86 -define webp:method=6 img/hero.webp
FONT="$(fc-match -f '%{file}' 'JetBrainsMono Nerd Font Mono:bold')"
magick -size 1200x630 'xc:#0b0e14' \( -background none -density 300 favicon.svg -resize 68x68 \) -geometry +90+40 -composite \
    \( "$T/hero.png" -resize 1020x \) -geometry +90+215 -composite \
    -density 72 -font "$FONT" -fill '#f2f4fa' -pointsize 72 -annotate +178+98 prodigee \
    -fill '#f5a623' -pointsize 30 -annotate +94+172 'A whole studio, in one rack.' -strip img/og.png
