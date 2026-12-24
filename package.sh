#!/bin/sh
# Builds the public LINUX-909 install packages into dist/packages/:
#   .deb (Debian, Ubuntu, Mint…), .rpm (Fedora, openSUSE…), .pkg.tar.zst (Arch, Manjaro…)
#   and a .tar.gz with install.sh for any other distribution.
# The packages install the VST3 plug-in in /usr/lib/vst3, the CLAP plug-in in /usr/lib/clap
# and the stand-alone app in /usr/bin (with a menu entry).
# The .rpm needs rpmbuild (set RPMBUILD=/path/to/rpmbuild if it isn't on PATH).
set -e
cd "$(dirname "$0")"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
NAME=linux909
OUT="$(pwd)/dist/packages"
WORK="$(pwd)/target/packaging"
rm -rf "$OUT" "$WORK"
mkdir -p "$OUT" "$WORK"

CARGO_TARGET_DIR=target/public cargo build --release
SO=target/public/release/liblinux909.so
APP=target/public/release/linux909

# --- the files, laid out as they are installed -------------------------------------------
ROOT="$WORK/root"
mkdir -p "$ROOT/usr/lib/vst3/LINUX-909.vst3/Contents/x86_64-linux" "$ROOT/usr/lib/clap" "$ROOT/usr/bin" \
         "$ROOT/usr/share/applications" "$ROOT/usr/share/icons/hicolor/256x256/apps" "$ROOT/usr/share/doc/$NAME"
install -m 755 "$SO" "$ROOT/usr/lib/vst3/LINUX-909.vst3/Contents/x86_64-linux/LINUX-909.so"
install -m 755 "$SO" "$ROOT/usr/lib/clap/LINUX-909.clap"
install -m 755 "$APP" "$ROOT/usr/bin/linux909"
install -m 644 packaging/linux909.desktop "$ROOT/usr/share/applications/linux909.desktop"
install -m 644 packaging/linux909.png "$ROOT/usr/share/icons/hicolor/256x256/apps/linux909.png"
install -m 644 README.md "$ROOT/usr/share/doc/$NAME/README.md"
install -m 644 LICENSE "$ROOT/usr/share/doc/$NAME/LICENSE"
# the complete, unchanged sample set the hi-hats and cymbals come from (its terms ask for the whole set)
mkdir -p "$ROOT/usr/share/$NAME"
cp -r assets/rob-roy-909 "$ROOT/usr/share/$NAME/rob-roy-909"
chmod -R u=rwX,go=rX "$ROOT/usr/share/$NAME"
cat > "$ROOT/usr/share/doc/$NAME/copyright" <<EOF
LINUX-909, copyright (C) 2026 cp1975-byte
Source: https://github.com/cp1975-byte/linux-909
License: GPL-3.0-or-later. The full text is in LICENSE, next to this file.

The hi-hat and cymbal samples built into the program are the free "Roland TR-909 Rhythm Composer
Samples" set by Rob Roy Recordings (1995), included unchanged and not for profit, under the terms in
/usr/share/linux909/rob-roy-909/TR909SET.TXT, together with the complete set. They are not covered by the GPL.
EOF
chmod 644 "$ROOT/usr/share/doc/$NAME/copyright"
SIZE_KB=$(du -sk "$ROOT/usr" | cut -f1)
SUMMARY="909-style drum machine: VST3 + CLAP plug-in and stand-alone app"

# --- .deb ---------------------------------------------------------------------------------
DEB="$WORK/deb"
cp -a "$ROOT" "$DEB"
mkdir -p "$DEB/DEBIAN"
cat > "$DEB/DEBIAN/control" <<EOF
Package: $NAME
Version: $VERSION
Architecture: amd64
Maintainer: LINUX-909 <noreply@users.noreply.github.com>
Installed-Size: $SIZE_KB
Depends: libc6 (>= 2.39), libgl1, libx11-6, libx11-xcb1, libxcb1
Recommends: libpulse0 | libasound2t64 | libasound2
Section: sound
Priority: optional
Homepage: https://github.com/cp1975-byte/linux-909
Description: $SUMMARY
 LINUX-909 is a rhythm composer modelled on the classic 909 drum machine:
 11 voices (analog-style drums, sampled hi-hats and cymbals), a step sequencer
 with variations A-H, flam, sub steps, shuffle, accent, per-instrument outputs,
 MIDI learn, MIDI/WAV export and a bank of classic 909 grooves.
 Installs the VST3 plug-in in /usr/lib/vst3, the CLAP plug-in in /usr/lib/clap
 and the stand-alone app with a menu entry.
EOF
dpkg-deb --root-owner-group --build "$DEB" "$OUT/${NAME}_${VERSION}_amd64.deb" >/dev/null

# --- .rpm ---------------------------------------------------------------------------------
RPMBUILD=${RPMBUILD:-$(command -v rpmbuild || true)}
if [ -n "$RPMBUILD" ]; then
    # rpmbuild can't cope with spaces in paths: work in a temporary folder
    R=$(mktemp -d /tmp/linux909-rpm.XXXXXX)
    mkdir -p "$R/SPECS" "$R/BUILD" "$R/RPMS"
    cp -a "$ROOT" "$R/root"
    cat > "$R/SPECS/$NAME.spec" <<EOF
Name:           $NAME
Version:        $VERSION
Release:        1
Summary:        $SUMMARY
License:        GPL-3.0-or-later
URL:            https://github.com/cp1975-byte/linux-909
BuildArch:      x86_64
AutoReqProv:    no
Requires:       libGL.so.1()(64bit), libX11.so.6()(64bit), libX11-xcb.so.1()(64bit), libxcb.so.1()(64bit)
%define _build_id_links none
%define debug_package %{nil}
%define __os_install_post %{nil}

%description
LINUX-909 is a rhythm composer modelled on the classic 909 drum machine.
Installs the VST3 plug-in in /usr/lib/vst3, the CLAP plug-in in /usr/lib/clap
and the stand-alone app with a menu entry.

%install
mkdir -p %{buildroot}
cp -a $R/root/usr %{buildroot}/

%files
/usr/lib/vst3/LINUX-909.vst3
/usr/lib/clap/LINUX-909.clap
/usr/bin/linux909
/usr/share/applications/linux909.desktop
/usr/share/icons/hicolor/256x256/apps/linux909.png
/usr/share/doc/$NAME
/usr/share/$NAME
EOF
    "$RPMBUILD" --quiet --define "_topdir $R" --define "_rpmdir $R/RPMS" -bb "$R/SPECS/$NAME.spec"
    cp "$R"/RPMS/x86_64/*.rpm "$OUT/${NAME}-${VERSION}-1.x86_64.rpm"
    rm -rf "$R"
else
    echo "rpmbuild not found: skipping the .rpm"
fi

# --- Arch .pkg.tar.zst --------------------------------------------------------------------
python3 -I packaging/make_arch.py "$ROOT" "$OUT/${NAME}-${VERSION}-1-x86_64.pkg.tar.zst" "$VERSION" "$SUMMARY" "$SIZE_KB"

# --- .tar.gz for any distribution ---------------------------------------------------------
T="$WORK/LINUX-909-$VERSION-linux-x86_64"
mkdir -p "$T"
cp -a "$ROOT/usr/lib/vst3/LINUX-909.vst3" "$T/"
install -m 755 "$SO" "$T/LINUX-909.clap"
install -m 755 "$APP" "$T/linux909"
install -m 755 packaging/install.sh "$T/install.sh"
install -m 644 packaging/linux909.desktop packaging/linux909.png README.md LICENSE "$T/"
cp -r assets/rob-roy-909 "$T/rob-roy-909"
tar -C "$WORK" --owner=0 --group=0 -czf "$OUT/LINUX-909-$VERSION-linux-x86_64.tar.gz" "$(basename "$T")"

(cd "$OUT" && sha256sum * > SHA256SUMS)
echo "Packages are in $OUT:"
ls -1 "$OUT"
