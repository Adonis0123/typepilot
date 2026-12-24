#!/bin/bash
# Stage the signed Community build locally; optionally publish via --publish.
set -euo pipefail

caller_pwd=$(pwd)
cd "$(dirname "$0")/.."

usage() {
  cat <<'EOF'
Usage: scripts/prepare-release.sh [--dry-run] [--publish /tmp/whats-new.md] [--title "text"] [extra-asset...]

Stage the signed macOS Community build locally under build/.
Without --publish, this script never tags, uploads, or publishes.

Options:
  --publish <file>   Merge non-empty Markdown notes (keep outside the repo) and
                     publish via macos-release.py publish-community.
  --title <text>     Optional release title suffix (requires --publish).
  --dry-run          Run local verification and print the publish plan without
                     remote writes (requires --publish).
  -h, --help         Show this help message.
EOF
}

resolve_caller_path() {
  local p=$1
  if [[ "$p" = /* ]]; then
    printf '%s\n' "$p"
  else
    printf '%s/%s\n' "$caller_pwd" "$p"
  fi
}

dry_run=0
publish_notes=""
release_title=""
extra_assets=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    --dry-run)
      dry_run=1
      shift
      ;;
    --publish)
      if [[ $# -lt 2 || -z "$2" ]]; then
        echo "Missing value for --publish." >&2
        usage >&2
        exit 64
      fi
      publish_notes=$2
      shift 2
      ;;
    --publish=*)
      publish_notes=${1#--publish=}
      if [[ -z "$publish_notes" ]]; then
        echo "Missing value for --publish." >&2
        usage >&2
        exit 64
      fi
      shift
      ;;
    --title)
      if [[ $# -lt 2 || -z "$2" ]]; then
        echo "Missing value for --title." >&2
        usage >&2
        exit 64
      fi
      release_title=$2
      shift 2
      ;;
    --title=*)
      release_title=${1#--title=}
      if [[ -z "$release_title" ]]; then
        echo "Missing value for --title." >&2
        usage >&2
        exit 64
      fi
      shift
      ;;
    --)
      shift
      while [[ $# -gt 0 ]]; do
        extra_assets+=("$1")
        shift
      done
      ;;
    -*)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 64
      ;;
    *)
      extra_assets+=("$1")
      shift
      ;;
  esac
done

notes_path=""
resolved_extra_assets=()

if [[ -z "$publish_notes" ]]; then
  if [[ "$dry_run" -eq 1 ]]; then
    echo "--dry-run requires --publish <file>." >&2
    usage >&2
    exit 64
  fi
  if [[ -n "$release_title" ]]; then
    echo "--title requires --publish <file>." >&2
    usage >&2
    exit 64
  fi
  if [[ ${#extra_assets[@]} -gt 0 ]]; then
    echo "Extra assets require --publish <file>." >&2
    usage >&2
    exit 64
  fi
else
  notes_path=$(resolve_caller_path "$publish_notes")
  if [[ ! -f "$notes_path" || ! -r "$notes_path" ]]; then
    echo "Release notes file not found or not readable: $publish_notes" >&2
    exit 1
  fi
  if [[ ! -s "$notes_path" ]] || ! grep -q '[^[:space:]]' "$notes_path"; then
    echo "Release notes file is empty: $publish_notes" >&2
    exit 1
  fi
  for raw_asset in ${extra_assets[@]+"${extra_assets[@]}"}; do
    if [[ -z "$raw_asset" ]]; then
      echo "Extra asset path must not be empty." >&2
      usage >&2
      exit 64
    fi
    asset_path=$(resolve_caller_path "$raw_asset")
    if [[ ! -f "$asset_path" || ! -r "$asset_path" ]]; then
      echo "Extra asset not found or not readable: $raw_asset" >&2
      exit 1
    fi
    resolved_extra_assets+=("$asset_path")
  done
fi

if [[ -n "$(git status --porcelain)" ]]; then
  echo "Working tree has local changes. Commit or remove them first so the release matches one commit (keep --publish notes outside the repository, e.g. /tmp/whats-new.md)." >&2
  exit 1
fi
commit=$(git rev-parse HEAD)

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
release_repo=Adonis0123/typepilot

if [[ -n "$publish_notes" && "$dry_run" -eq 0 ]]; then
  origin_ls=$(git ls-remote origin HEAD)
  origin_head=$(printf '%s\n' "$origin_ls" | awk 'NR==1 {print $1}')
  if [[ -z "$origin_head" || "$origin_head" != "$commit" ]]; then
    origin_head_short=${origin_head:0:12}
    echo "Local HEAD (${commit:0:12}) does not match origin default branch HEAD (${origin_head_short:-missing}). Push this commit first." >&2
    exit 1
  fi
  gh_err=""
  if gh_err=$(gh release view "v$version" --repo "$release_repo" 2>&1 >/dev/null); then
    echo "A release or draft for v$version already exists in $release_repo." >&2
    exit 1
  else
    case "$(printf '%s' "$gh_err" | tr '[:upper:]' '[:lower:]')" in
      *"not found"*) ;;
      *)
        echo "Could not check whether release v$version already exists in $release_repo: $gh_err" >&2
        exit 1
        ;;
    esac
  fi
fi

# Run local checks before exporting signing and Sparkle environment variables.
scripts/verify.sh

export MACOS_APP_RELEASE_REPOSITORY="$release_repo"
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

post_commit=$(git rev-parse HEAD)
if [[ "$post_commit" != "$commit" ]]; then
  echo "HEAD changed during release build ($commit -> $post_commit)." >&2
  exit 1
fi
if [[ -n "$(git status --porcelain)" ]]; then
  echo "Working tree became dirty during release build." >&2
  exit 1
fi

if [[ -z "$publish_notes" ]]; then
  echo "Local release artifacts for v$version are staged under build/. Nothing was tagged, uploaded, or published."
  exit 0
fi

publish_cmd=(
  python3 "$release" --repo . publish-community "v$version"
  --notes-file "$notes_path"
)
if [[ -n "$release_title" ]]; then
  publish_cmd+=(--title "$release_title")
fi
for asset_path in ${resolved_extra_assets[@]+"${resolved_extra_assets[@]}"}; do
  publish_cmd+=(--extra-asset "$asset_path")
done
if [[ "$dry_run" -eq 1 ]]; then
  publish_cmd+=(--dry-run)
fi
"${publish_cmd[@]}"
