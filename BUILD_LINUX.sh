#!/usr/bin/env bash
set -euo pipefail

echo "Building TSedit v0.5 (BETA) for Linux..."
cargo build --release -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
cargo build --release -p tsedit-installer

echo
echo "Build complete:"
echo "  target/release/tsedit"
echo "  target/release/tseditcli"
echo "  target/release/tsedit-installer"
