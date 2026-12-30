#!/bin/sh
# Builds the Windows plug-ins (64-bit VST3 and CLAP) on Linux and packs them in
# dist/packages/LINUX-9009-<version>-windows-x86_64.zip, and as an installer, …-setup.exe.
# Needs the MinGW-w64 compiler (Debian, Ubuntu: mingw-w64; Fedora: mingw64-gcc; Arch: mingw-w64-gcc),
# NSIS (package nsis) and Rust's Windows target: rustup target add x86_64-pc-windows-gnu
# Run it after package.sh, which empties dist/packages first.
set -e
cd "$(dirname "$0")"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TARGET=x86_64-pc-windows-gnu
OUT="$(pwd)/dist/packages"
DIR="LINUX-9009-$VERSION-windows-x86_64"
WORK="$(pwd)/target/packaging-windows"
rm -rf "$WORK"
mkdir -p "$OUT" "$WORK/$DIR/LINUX-9009.vst3/Contents/x86_64-win"

CARGO_TARGET_DIR=target/public cargo build --release --lib --target $TARGET
DLL=target/public/$TARGET/release/linux9009.dll

cp "$DLL" "$WORK/$DIR/LINUX-9009.vst3/Contents/x86_64-win/LINUX-9009.vst3"
cp "$DLL" "$WORK/$DIR/LINUX-9009.clap"
cp README.md LICENSE "$WORK/$DIR/"
sed 's/$/\r/' packaging/INSTALL-WINDOWS.txt > "$WORK/$DIR/INSTALL.txt"
cp assets/fonts/LICENSE-LiberationSans.txt "$WORK/$DIR/"
# the complete, unchanged sample set the hi-hats and cymbals come from (its terms ask for the whole set)
cp -r assets/rob-roy-909 "$WORK/$DIR/rob-roy-909"
rm -f "$OUT/$DIR.zip"
(cd "$WORK" && python3 -I -m zipfile -c "$OUT/$DIR.zip" "$DIR")
makensis -V2 -INPUTCHARSET UTF8 -DVERSION="$VERSION" -DSRC="$WORK/$DIR" -DOUT="$OUT/$DIR-setup.exe" packaging/installer.nsi
(cd "$OUT" && rm -f SHA256SUMS && sha256sum * > SHA256SUMS)
echo "Built $OUT/$DIR.zip and $DIR-setup.exe"
