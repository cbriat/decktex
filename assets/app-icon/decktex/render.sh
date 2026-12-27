#!/usr/bin/env bash
# Render DeckTeX's icons from the SVGs here (made by make_icons.py). Needs resvg; the .icns needs
# sips and iconutil (macOS). The outputs are committed, so builds never need these tools.
#
#   deck.svg (the default) → ../deckcraft-1024.png, ../hicolor/*/apps/ai.storyteller.deckcraft.png,
#                            ../hicolor/scalable/…svg, ../deckcraft-mark.svg, then
#                            ../deckcraft.ico and ../deckcraft.icns (packaging/icons.sh)
#   each icon              → <name>-512.png, the icons Settings ▸ App icon offers
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DIR="$(dirname "$HERE")"
ID=ai.storyteller.deckcraft
for name in deck screen slide play; do
  resvg -w 512 "$HERE/$name.svg" "$HERE/$name-512.png"
done
resvg -w 1024 "$HERE/deck.svg" "$DIR/deckcraft-1024.png"
for s in 16 24 32 48 64 128 256 512; do
  resvg -w "$s" "$HERE/deck.svg" "$DIR/hicolor/${s}x${s}/apps/$ID.png"
done
cp "$HERE/deck.svg" "$DIR/hicolor/scalable/apps/$ID.svg"
cp "$HERE/deck.svg" "$DIR/deckcraft-mark.svg"
"$DIR/../../packaging/icons.sh"
