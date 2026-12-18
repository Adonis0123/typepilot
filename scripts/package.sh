#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
# This lightweight package never embeds the updater or subscribes to a release channel.
unset MACOS_APP_SPARKLE_PUBLIC_KEY TYPEPILOT_SPARKLE_PUBLIC_KEY
export MACOSX_DEPLOYMENT_TARGET=14.0
version=$(cargo pkgid --locked -p typepilot)
version=${version##*[#@]}
suffix=""
if [[ "${TYPEPILOT_SIGN_IDENTITY:--}" == "-" ]]; then
  suffix=".adhoc"
fi
# Rust panic locations can otherwise reveal the builder's home directory.
if [[ -z "${RUSTFLAGS:-}${CARGO_ENCODED_RUSTFLAGS:-}" ]]; then
  printf -v CARGO_ENCODED_RUSTFLAGS '%s\037%s\037%s' \
    "--remap-path-prefix=$HOME=home" "--remap-path-prefix=$PWD=." \
    "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=cargo"
  export CARGO_ENCODED_RUSTFLAGS
fi
cargo build --locked --release --workspace
app="target/TypePilot.app"
panel="$app/Contents/Helpers/TypePilotPanel.app"
swift scripts/icon.swift target/TypePilot.iconset
iconutil -c icns target/TypePilot.iconset -o target/TypePilot.icns

bundle() {
  local root=$1 binary=$2 id=$3 agent=$4
  mkdir -p "$root/Contents/MacOS" "$root/Contents/Resources"
  install -m 755 "target/release/$binary" "$root/Contents/MacOS/$binary"
  cp target/TypePilot.icns "$root/Contents/Resources/"
  cat > "$root/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>app.typepilot.$id$suffix</string>
<key>CFBundleExecutable</key><string>$binary</string>
<key>CFBundleIconFile</key><string>TypePilot.icns</string>
<key>CFBundleName</key><string>TypePilot</string>
<key>CFBundleDisplayName</key><string>TypePilot</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSUIElement</key><$agent/>
</dict></plist>
PLIST
  plutil -lint "$root/Contents/Info.plist"
}
bundle "$app" typepilot core true
bundle "$panel" typepilot-panel panel false
cp LICENSE platforms/macos/Resources/ThirdPartyNotices.txt "$app/Contents/Resources/"
cp platforms/macos/vendor/MacIMEKitC/LICENSE "$app/Contents/Resources/MacIMEKitC-LICENSE"
cp platforms/macos/vendor/MacIMEKitC/README.md "$app/Contents/Resources/MacIMEKitC-SOURCE.md"
if [[ -z "${TYPEPILOT_SIGN_IDENTITY:-}" ]]; then
  echo "Local ad hoc build. Set TYPEPILOT_SIGN_IDENTITY for a stable signing identity." >&2
fi
for bundle in "$panel" "$app"; do
  codesign --force --sign "${TYPEPILOT_SIGN_IDENTITY:--}" --timestamp=none "$bundle"
done
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent "$app" target/TypePilot-macOS.zip
echo "$app"
