#!/bin/sh
# Installs Shelf for Olo for this account: its program in PREFIX/bin, its
# desktop entry and its icon under PREFIX/share. PREFIX is ~/.local
# unless given. Run it from the unpacked folder:
#
#   ./install.sh [PREFIX]
#
# Everything is copied in under hidden names first and then renamed into
# place, the program last. So if a step fails, the old program is still
# there, and a Shelf that is running keeps running until it is started
# again.
set -eu
PREFIX=${1:-$HOME/.local}
case $PREFIX in /*) ;; *) PREFIX=$(pwd)/$PREFIX ;; esac
HERE=$(cd "$(dirname "$0")" && pwd)
ID=io.github.florisvlasveld.Shelf
BIN=$PREFIX/bin APPS=$PREFIX/share/applications ICONS=$PREFIX/share/icons/hicolor/scalable/apps
trap 'rm -f "$BIN/.shelf.new" "$APPS/.$ID.desktop.new" "$ICONS/.$ID.svg.new"' EXIT
mkdir -p "$BIN" "$APPS" "$ICONS"
cp "$HERE/bin/shelf" "$BIN/.shelf.new"
chmod 755 "$BIN/.shelf.new"
# (By its path: Olo's session has only Olo's own folder on PATH.)
sed "s|^Exec=shelf$|Exec=$PREFIX/bin/shelf|" "$HERE/share/applications/$ID.desktop" > "$APPS/.$ID.desktop.new"
cp "$HERE/share/icons/hicolor/scalable/apps/$ID.svg" "$ICONS/.$ID.svg.new"
mv -f "$ICONS/.$ID.svg.new" "$ICONS/$ID.svg"
mv -f "$APPS/.$ID.desktop.new" "$APPS/$ID.desktop"
mv -f "$BIN/.shelf.new" "$BIN/shelf"
echo "Shelf is installed in $PREFIX ($(cat "$HERE/BUILT-FOR" 2> /dev/null || echo 'Olo release unknown'))."
echo "Start it from Deskbar's Olo menu, under Other Applications ▸ Accessories, or run shelf in Terminal."
echo "From then on it starts when you log in."
