#!/usr/bin/env bash
# Build the small signed updater and the complete first download independently.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)
test -n "$version"
mkdir -p target/packages
case "$RUNNER_OS" in
  Windows)
    cargo build --release --locked -p collector
    cp target/release/collector.exe "target/packages/Collector_$version.exe"
    cargo build --release --locked --manifest-path inputs/100mscript/Cargo.toml --bin 100mscript --target-dir target
    cargo build --release --locked --manifest-path inputs/xmltocsv/Cargo.toml -p xmltocsv --target-dir target
    python scripts/package-windows.py inputs/100mscript inputs/xmltocsv
    cp "target/dist/Collector_${version}_windows_x64.zip" target/packages/Collector-Windows-x64.zip
    ;;
  macOS)
    test "$(uname -m)" = arm64
    bash scripts/package-macos.sh
    cp "target/dist/Collector_${version}_macos_arm64.zip" target/packages/
    bash inputs/100mscript/scripts/package-macos.sh
    bash inputs/xmltocsv/scripts/package-macos.sh
    bash scripts/package-macos.sh inputs/100mscript/target/release/100mscript.app inputs/xmltocsv/target/release/XmlToCsv.app
    cp "target/dist/Collector_${version}_macos_arm64.zip" target/packages/Collector-macOS-arm64.zip
    ;;
  *) exit 1 ;;
esac
