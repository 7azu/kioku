#!/bin/sh
# Builds kioku and installs it for the current user, with an entry for the
# app launcher. `./install.sh --remove` takes it out again (your cards in
# ~/.local/share/kioku stay).
set -eu
cd "$(dirname "$0")"

data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/kioku"
desktop="$data/applications/kioku.desktop"
icons="$data/icons/hicolor"
sizes="48 64 128 256 512"

refresh() {
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons" 2>/dev/null || true
}

if [ "${1:-}" = "--remove" ]; then
    rm -f "$bin" "$desktop" "$icons/scalable/apps/kioku.svg"
    for size in $sizes; do rm -f "$icons/${size}x${size}/apps/kioku.png"; done
    refresh
    echo "kioku removed. Your collection in $data/kioku stays."
    exit 0
fi

[ -d node_modules ] || npm install
npm run tauri build -- --no-bundle

install -Dm755 target/release/kioku "$bin"
# an earlier version installed a vector icon, which would win over the new one
rm -f "$icons/scalable/apps/kioku.svg"
for size in $sizes; do
    target="$icons/${size}x${size}/apps/kioku.png"
    mkdir -p "$(dirname "$target")"
    magick src-tauri/icons/icon.png -resize "${size}x${size}" "$target"
done
mkdir -p "$data/applications"
cat > "$desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=kioku
GenericName=Flashcards
Comment=Flashcards with spaced repetition
Exec=$bin
Icon=kioku
Terminal=false
Categories=Education;
Keywords=anki;flashcards;study;learn;kanji;karteikarten;lernen;
StartupWMClass=kioku
ENTRY
refresh
echo "kioku installed: $bin"
