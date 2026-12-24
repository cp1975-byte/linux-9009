#!/bin/sh
# Builds the optimised plug-in and puts ready-to-use VST3 and CLAP bundles in dist/.
set -e
cd "$(dirname "$0")"
cargo build --release
mkdir -p dist/LINUX-909.vst3/Contents/x86_64-linux
cp target/release/liblinux909.so dist/LINUX-909.vst3/Contents/x86_64-linux/LINUX-909.so
cp target/release/liblinux909.so dist/LINUX-909.clap
cp target/release/linux909 dist/linux909
echo "Bundles are in $(pwd)/dist"
