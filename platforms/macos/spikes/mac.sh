#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
if [ "$#" -ne 1 ] || [ "$1" != --build-only ]; then
    case "${1:-}" in [adpcw]) ;; *) exit 64 ;; esac
    case "${2:-}" in ''|*[!0-9]*|??????*) exit 64 ;; esac
    [ "$#" -eq 2 ] && [ "$2" -ge 1 ] && [ "$2" -le 10000 ] || exit 64
fi

app=target/TypePilotTypingProbe.app
mkdir -p "$app/Contents/MacOS"
cat >"$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>TypePilot 输入验证</string>
    <key>CFBundleIdentifier</key><string>app.typepilot.typing.preview</string>
    <key>CFBundleExecutable</key><string>typing-probe</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSUIElement</key><true/>
    <key>NSQuitAlwaysKeepsWindows</key><false/>
</dict></plist>
PLIST
clang -fobjc-arc -O2 -Wno-deprecated-declarations -Iplatforms/macos/vendor/MacIMEKitC \
    platforms/macos/spikes/mac.m platforms/macos/native/fallback.m platforms/macos/vendor/MacIMEKitC/MacIMEKitC.c \
    -framework Cocoa -framework Carbon -o "$app/Contents/MacOS/typing-probe"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
[ "$1" != --build-only ] || exit 0

out=$(mktemp -d "${TMPDIR:-/tmp}/typepilot-probe.XXXXXXXX")
trap 'rm -f "$out/report" "$out/errors" && rmdir "$out"' EXIT
open -n -W --stdout "$out/report" --stderr "$out/errors" "$app" --args "$@"
cat "$out/report"
if ! grep -qx 'result=0' "$out/report"; then
    cat "$out/errors" >&2
    exit 1
fi
