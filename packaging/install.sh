#!/bin/sh
# LINUX-9009 installer for any Linux distribution.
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
    rm -rf "$VST3/LINUX-9009.vst3"
    rm -f "$CLAP/LINUX-9009.clap" "$BIN/linux9009" \
          "$SHARE/applications/linux9009.desktop" "$SHARE/icons/hicolor/256x256/apps/linux9009.png"
    rm -rf "$SHARE/linux9009"
    echo "LINUX-9009 removed."
    exit 0
fi

mkdir -p "$VST3" "$CLAP" "$BIN" "$SHARE/applications" "$SHARE/icons/hicolor/256x256/apps"
rm -rf "$VST3/LINUX-9009.vst3"
cp -r LINUX-9009.vst3 "$VST3/"
install -m 755 LINUX-9009.clap "$CLAP/LINUX-9009.clap"
install -m 755 linux9009 "$BIN/linux9009"
install -m 644 linux9009.desktop "$SHARE/applications/linux9009.desktop"
install -m 644 linux9009.png "$SHARE/icons/hicolor/256x256/apps/linux9009.png"
rm -rf "$SHARE/linux9009/rob-roy-909"
mkdir -p "$SHARE/linux9009"
cp -r rob-roy-909 "$SHARE/linux9009/rob-roy-909"
# LINUX-9009 was called LINUX-909 before 2.0: remove that one
rm -rf "$VST3/LINUX-909.vst3" "$SHARE/linux909"
rm -f "$CLAP/LINUX-909.clap" "$BIN/linux909" "$SHARE/applications/linux909.desktop" "$SHARE/icons/hicolor/256x256/apps/linux909.png"

echo "LINUX-9009 installed:"
echo "  VST3 plug-in: $VST3/LINUX-9009.vst3"
echo "  CLAP plug-in: $CLAP/LINUX-9009.clap"
echo "  Stand-alone:  $BIN/linux9009"
echo "Rescan plug-ins in your music program to see it."
