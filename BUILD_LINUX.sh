#!/usr/bin/env bash
set -euo pipefail

echo "Building TSedit v0.6 (BETA) for Linux (x86_64)..."
cargo build --release -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
cargo build --release -p tsedit-installer

echo
echo "Build complete:"
echo "  target/release/tsedit"
echo "  target/release/tseditcli"
echo "  target/release/tsedit-installer"
echo
echo "For 32-bit Linux (i686), install the 32-bit target/sysroot and run:"
echo "  cargo build --release --target i686-unknown-linux-gnu -p vpkedit-core -p vpkedit-cli -p vpkedit-gui"
