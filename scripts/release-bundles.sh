#!/usr/bin/env bash
# Build the Windows updater and portable ZIP. The installer uses the same ZIP.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "${RUNNER_OS:-}" != Windows ]]; then
    echo "This workflow packages Windows builds only." >&2
    exit 1
fi
version=$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)
test -n "$version"
mkdir -p target/packages
cargo build --release --locked -p collector
cp target/release/collector.exe "target/packages/Collector_$version.exe"
cargo build --release --locked --manifest-path inputs/100mscript/Cargo.toml --bin 100mscript --target-dir target
cargo build --release --locked --manifest-path inputs/xmltocsv/Cargo.toml -p xmltocsv --target-dir target
python scripts/package-windows.py inputs/100mscript inputs/xmltocsv
cp "target/dist/Collector_${version}_windows_x64.zip" target/packages/Collector-Windows-x64.zip
