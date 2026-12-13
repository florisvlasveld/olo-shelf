#!/bin/sh
# Installs Shelf for Olo for this account: its program in PREFIX/bin, its
# desktop entry and its icon under PREFIX/share. PREFIX is ~/.local
# unless given. Run it from the unpacked folder:
#
#   ./install.sh [PREFIX]
#
# The program goes in under a new name first and is then renamed over the
# old one, so a Shelf that is running keeps running until it is started
# again.
set -eu
PREFIX=${1:-$HOME/.local}
case $PREFIX in /*) ;; *) PREFIX=$(pwd)/$PREFIX ;; esac
HERE=$(cd "$(dirname "$0")" && pwd)
ID=io.github.florisvlasveld.Shelf
mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor/scalable/apps"
cp "$HERE/bin/shelf" "$PREFIX/bin/.shelf.new"
chmod 755 "$PREFIX/bin/.shelf.new"
mv -f "$PREFIX/bin/.shelf.new" "$PREFIX/bin/shelf"
# (By its path: Olo's session has only Olo's own folder on PATH.)
sed "s|^Exec=shelf$|Exec=$PREFIX/bin/shelf|" "$HERE/share/applications/$ID.desktop" > "$PREFIX/share/applications/$ID.desktop"
cp "$HERE/share/icons/hicolor/scalable/apps/$ID.svg" "$PREFIX/share/icons/hicolor/scalable/apps/$ID.svg"
echo "Shelf is installed in $PREFIX ($(cat "$HERE/BUILT-FOR" 2> /dev/null || echo 'Olo release unknown'))."
echo "Start it from Deskbar's Olo menu, under Other Applications ▸ Accessories, or run shelf in Terminal."
echo "From then on it starts when you log in."
