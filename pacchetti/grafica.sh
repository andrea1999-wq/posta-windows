#!/bin/bash
# Draws the pictures of the Windows setup, at twice the size: on a dense screen they stay sharp. Needs imagemagick and a font: grafica.sh FONT.ttf
cd "$(dirname "$0")/grafica" || exit 1
f=$1; i=../../icons/icon.png
convert -size 328x628 gradient:'#2b7dff'-'#0a3fae' \
  \( -size 328x628 xc:none -fill '#ffffff14' -draw 'circle 330,60 330,250' -draw 'circle -20,640 -20,430' -fill '#ffffff10' -draw 'circle 60,330 60,420' \) -composite \
  \( -size 180x180 xc:none -fill '#0000003a' -draw 'roundrectangle 22,28 158,164 34,34' -blur 0x10 \) -gravity north -geometry +0+140 -composite \
  \( "$i" -resize 136x136 \) -gravity north -geometry +0+158 -composite \
  -font "$f" -pointsize 50 -fill white -gravity north -annotate +0+318 'Posta' -alpha off -type TrueColor BMP3:lato.bmp
convert -size 300x114 xc:white \( "$i" -resize 74x74 \) -gravity east -geometry +22+0 -composite -alpha off -type TrueColor BMP3:testata.bmp
