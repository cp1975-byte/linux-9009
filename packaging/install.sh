#!/bin/sh
# LINUX-909 installer for any Linux distribution.
#   ./install.sh             install for this user  (~/.vst3, ~/.clap, ~/.local)
#   sudo ./install.sh        install for everyone   (/usr/lib/vst3, /usr/lib/clap, /usr)
#   ./install.sh --uninstall remove it again (use sudo if it was installed with sudo)
set -e
cd "$(dirname "$0")"

if [ "$(id -u)" = "0" ]; then
    VST3=/usr/lib/vst3; CLAP=/usr/lib/clap; BIN=/usr/bin; SHARE=/usr/share
else
    VST3="$HOME/.vst3"; CLAP="$HOME/.clap"; BIN="$HOME/.local/bin"; SHARE="$HOME/.local/share"
fi

if [ "$1" = "--uninstall" ]; then
    rm -rf "$VST3/LINUX-909.vst3"
    rm -f "$CLAP/LINUX-909.clap" "$BIN/linux909" \
          "$SHARE/applications/linux909.desktop" "$SHARE/icons/hicolor/256x256/apps/linux909.png"
    rm -rf "$SHARE/linux909"
    echo "LINUX-909 removed."
    exit 0
fi

mkdir -p "$VST3" "$CLAP" "$BIN" "$SHARE/applications" "$SHARE/icons/hicolor/256x256/apps"
rm -rf "$VST3/LINUX-909.vst3"
cp -r LINUX-909.vst3 "$VST3/"
install -m 755 LINUX-909.clap "$CLAP/LINUX-909.clap"
install -m 755 linux909 "$BIN/linux909"
install -m 644 linux909.desktop "$SHARE/applications/linux909.desktop"
install -m 644 linux909.png "$SHARE/icons/hicolor/256x256/apps/linux909.png"
rm -rf "$SHARE/linux909/rob-roy-909"
mkdir -p "$SHARE/linux909"
cp -r rob-roy-909 "$SHARE/linux909/rob-roy-909"

echo "LINUX-909 installed:"
echo "  VST3 plug-in: $VST3/LINUX-909.vst3"
echo "  CLAP plug-in: $CLAP/LINUX-909.clap"
echo "  Stand-alone:  $BIN/linux909"
echo "Rescan plug-ins in your music program to see it."
