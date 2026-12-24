#!/bin/sh
# Builds the optimised plug-in and puts ready-to-use VST3 and CLAP bundles in dist/.
set -e
cd "$(dirname "$0")"
cargo build --release
mkdir -p dist/LINUX-9009.vst3/Contents/x86_64-linux
cp target/release/liblinux9009.so dist/LINUX-9009.vst3/Contents/x86_64-linux/LINUX-9009.so
cp target/release/liblinux9009.so dist/LINUX-9009.clap
cp target/release/linux9009 dist/linux9009
echo "Bundles are in $(pwd)/dist"
