#!/bin/bash
# Stage the signed Community build locally. Never tag, upload or publish.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${MACOS_APP_KIT:?Set MACOS_APP_KIT to a trusted macos-app-kit checkout}"
: "${TYPEPILOT_SIGNING_DIR:?Set TYPEPILOT_SIGNING_DIR to the owner-only signing directory outside this repository}"
dev="$MACOS_APP_KIT/skills/macos-app-dev/scripts/macos-dev.py"
release="$MACOS_APP_KIT/skills/macos-app-release/scripts/macos-release.py"
[[ -f "$dev" && -f "$release" ]] || { echo "Both macos-app-kit skills are required." >&2; exit 1; }
[[ ! -L "$TYPEPILOT_SIGNING_DIR" && -d "$TYPEPILOT_SIGNING_DIR" ]] || exit 1
keys=$(cd "$TYPEPILOT_SIGNING_DIR" && pwd -P)
case "$keys/" in
  "$(pwd -P)/"*) echo "Keep signing material outside the repository." >&2; exit 1 ;;
esac
for item in "$keys" "$keys/typepilot.crt" "$keys/sparkle-public.txt" "$keys/sparkle-private.key"; do
  if [[ -L "$item" || ! -O "$item" || $(stat -f '%Lp' "$item") != ?00 ]]; then
    echo "Expected owner-only signing files and directory." >&2
    exit 1
  fi
done
for file in typepilot.crt sparkle-public.txt sparkle-private.key; do
  [[ -s "$keys/$file" && -f "$keys/$file" ]] || { echo "Missing $file" >&2; exit 1; }
done

version=$(cargo pkgid --locked -p typepilot)
version=${version##*[#@]}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Invalid Cargo version" >&2; exit 1; }
export MACOS_APP_RELEASE_REPOSITORY=Adonis0123/typepilot
export MACOS_APP_NOTARIZE=0 MACOS_APP_ARCHS=arm64 MACOSX_DEPLOYMENT_TARGET=14.0
export MACOS_APP_SIGN_IDENTITY MACOS_APP_SPARKLE_PUBLIC_KEY
MACOS_APP_SIGN_IDENTITY=$(openssl x509 -in "$keys/typepilot.crt" -noout -fingerprint -sha1 |
  sed 's/.*=//;s/://g')
[[ "$MACOS_APP_SIGN_IDENTITY" =~ ^[0-9A-F]{40}$ ]] || exit 1
MACOS_APP_SPARKLE_PUBLIC_KEY=$(cat "$keys/sparkle-public.txt")
[[ "$MACOS_APP_SPARKLE_PUBLIC_KEY" =~ ^[A-Za-z0-9+/]{43}=$ ]] || exit 1
# Keep the release build separate from the live development app.
export CARGO_TARGET_DIR="$PWD/build/cargo.noindex"
[[ ! -L build && ! -L "$CARGO_TARGET_DIR" ]] || exit 1
python3 "$dev" --repo . diagnose --strict
# codesign recreates executables under the inherited mask. A distributable app needs all execute bits.
(
  umask 022
  python3 "$dev" --repo . bundle --version "$version" --require-universal
  python3 scripts/check-bundle.py
  python3 "$release" --repo . package-dmg
)
python3 "$release" --repo . make-appcast < "$keys/sparkle-private.key"
python3 "$release" --repo . prepare-release "v$version"
