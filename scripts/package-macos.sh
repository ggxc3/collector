#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked -p collector
version=$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)
test -n "$version"
mkdir -p target/dist
stage=$(mktemp -d "target/release/app.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/Collector.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp target/release/collector "$contents/MacOS/"
cp assets/icon.icns "$contents/Resources/"
# Optional offline starter tools. Never copy a checkout or user data into a release.
for source in "$@"; do
    codesign --verify --deep --strict "$source"
    case "$(basename "$source")" in
        100mscript.app) id=100mscript ;;
        XmlToCsv.app) id=xmltocsv ;;
        *) echo "Neznámy balík: $source" >&2; exit 1 ;;
    esac
    tool="$contents/Resources/Tools/$id"
    mkdir -p "$tool"
    ditto --norsrc "$source" "$tool/$(basename "$source")"
    plutil -extract CFBundleShortVersionString raw -o - "$source/Contents/Info.plist" > "$tool/version.txt"
done
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Collector</string>
  <key>CFBundleDisplayName</key><string>Collector</string>
  <key>CFBundleIdentifier</key><string>sk.ggxc3.collector</string>
  <key>CFBundleExecutable</key><string>collector</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
zip="target/dist/Collector_${version}_macos_$(uname -m).zip"
ditto -c -k --norsrc --keepParent "$app" "$zip"
unzip -tq "$zip"
if [[ -d target/release/Collector.app ]]; then
    mv target/release/Collector.app "$stage/previous.app"
fi
mv "$app" target/release/Collector.app
