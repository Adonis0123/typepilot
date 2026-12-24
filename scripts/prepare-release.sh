#!/bin/bash
# Stage the signed Community build locally; optionally publish via --publish.
set -euo pipefail

caller_pwd=$(pwd)
cd "$(dirname "$0")/.."
repo_root_real=$(pwd -P)

usage() {
  cat <<'EOF'
Usage: scripts/prepare-release.sh [--dry-run] [--publish /tmp/whats-new.md] [--title "text"] [extra-asset...]

Stage the signed macOS Community build locally under build/.
Without --publish, this script never tags, uploads, or publishes.

Options:
  --publish <file>   Merge non-empty Markdown notes (keep outside the repo) and
                     publish via macos-release.py publish-community.
  --title <text>     Optional release title suffix (requires --publish).
  --dry-run          Run local build/packaging and read-only GitHub continuity
                     checks, then print the publish plan without creating,
                     uploading, or publishing any release (requires --publish).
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

require_clean_worktree() {
  local phase_msg=$1
  local status_out
  status_out=$(git status --porcelain --untracked-files=normal)
  if [[ -n "$status_out" ]]; then
    echo "$phase_msg" >&2
    exit 1
  fi
}

reject_path_inside_repo() {
  local target_path=$1
  local err_msg=$2
  local rc=0
  set +e
  python3 - "$repo_root_real" "$target_path" <<'PY'
import os
import sys
from pathlib import Path

try:
    repo = Path(sys.argv[1]).resolve(strict=True)
    raw = Path(os.path.abspath(sys.argv[2]))
    resolved = raw.resolve(strict=True)
    for candidate in (raw, *raw.parents, resolved, *resolved.parents):
        if candidate.samefile(repo):
            sys.exit(2)
except (OSError, RuntimeError):
    sys.exit(3)
PY
  rc=$?
  set -e
  if [[ "$rc" -eq 2 ]]; then
    echo "$err_msg" >&2
    exit 1
  elif [[ "$rc" -ne 0 ]]; then
    echo "Could not verify path is outside the repository: $target_path" >&2
    exit 1
  fi
}

dry_run=0
has_publish=0
has_title=0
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
      if [[ "$has_publish" -eq 1 ]]; then
        echo "Duplicate --publish option." >&2
        usage >&2
        exit 64
      fi
      if [[ $# -lt 2 || -z "$2" ]]; then
        echo "Missing value for --publish." >&2
        usage >&2
        exit 64
      fi
      if [[ "$2" == -* ]]; then
        echo "Invalid value for --publish: '$2' starts with '-'. Use --publish=<path> or ./<file> if the filename starts with '-'." >&2
        usage >&2
        exit 64
      fi
      has_publish=1
      publish_notes=$2
      shift 2
      ;;
    --publish=*)
      if [[ "$has_publish" -eq 1 ]]; then
        echo "Duplicate --publish option." >&2
        usage >&2
        exit 64
      fi
      publish_notes=${1#--publish=}
      if [[ -z "$publish_notes" ]]; then
        echo "Missing value for --publish." >&2
        usage >&2
        exit 64
      fi
      has_publish=1
      shift
      ;;
    --title)
      if [[ "$has_title" -eq 1 ]]; then
        echo "Duplicate --title option." >&2
        usage >&2
        exit 64
      fi
      if [[ $# -lt 2 || -z "$2" ]]; then
        echo "Missing value for --title." >&2
        usage >&2
        exit 64
      fi
      if [[ "$2" == -* ]]; then
        echo "Invalid value for --title: '$2' starts with '-'. Use --title=<text> if the title starts with '-'." >&2
        usage >&2
        exit 64
      fi
      has_title=1
      release_title=$2
      shift 2
      ;;
    --title=*)
      if [[ "$has_title" -eq 1 ]]; then
        echo "Duplicate --title option." >&2
        usage >&2
        exit 64
      fi
      release_title=${1#--title=}
      if [[ -z "$release_title" ]]; then
        echo "Missing value for --title." >&2
        usage >&2
        exit 64
      fi
      has_title=1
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

if [[ "$has_publish" -eq 0 ]]; then
  if [[ "$dry_run" -eq 1 ]]; then
    echo "--dry-run requires --publish <file>." >&2
    usage >&2
    exit 64
  fi
  if [[ "$has_title" -eq 1 ]]; then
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
  reject_path_inside_repo "$notes_path" "Keep --publish notes outside the repository (e.g. /tmp/whats-new.md)."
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

if [[ -n "${GH_HOST:-}" && "$GH_HOST" != "github.com" ]]; then
  echo "Unsupported GH_HOST '$GH_HOST'. Release checks and uploads must target github.com." >&2
  exit 1
fi
export GH_HOST=github.com

require_clean_worktree "Working tree has local changes. Commit or remove them first so the release matches one commit (keep --publish notes outside the repository, e.g. /tmp/whats-new.md)."
commit=$(git rev-parse HEAD)

: "${MACOS_APP_KIT:?Set MACOS_APP_KIT to a trusted macos-app-kit checkout}"
: "${TYPEPILOT_SIGNING_DIR:?Set TYPEPILOT_SIGNING_DIR to the owner-only signing directory outside this repository}"
dev="$MACOS_APP_KIT/skills/macos-app-dev/scripts/macos-dev.py"
release="$MACOS_APP_KIT/skills/macos-app-release/scripts/macos-release.py"
[[ -f "$dev" && -f "$release" ]] || { echo "Both macos-app-kit skills are required." >&2; exit 1; }
if [[ "$has_publish" -eq 1 ]]; then
  if ! python3 "$release" publish-community --help >/dev/null 2>&1; then
    echo "MACOS_APP_KIT at $MACOS_APP_KIT does not support 'publish-community'. Update MACOS_APP_KIT before using --publish." >&2
    exit 1
  fi
fi
[[ ! -L "$TYPEPILOT_SIGNING_DIR" && -d "$TYPEPILOT_SIGNING_DIR" ]] || exit 1
keys=$(cd "$TYPEPILOT_SIGNING_DIR" && pwd -P)
reject_path_inside_repo "$keys" "Keep signing material outside the repository."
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

if [[ "$has_publish" -eq 1 && "$dry_run" -eq 0 ]]; then
  default_branch=$(gh api "repos/$release_repo" --jq '.default_branch')
  if [[ -z "$default_branch" ]]; then
    echo "Could not determine default branch for $release_repo." >&2
    exit 1
  fi
  remote_head=$(gh api "repos/$release_repo/git/ref/heads/$default_branch" --jq '.object.sha')
  if [[ ! "$remote_head" =~ ^[0-9a-f]{40}$ ]]; then
    echo "Could not resolve default branch '$default_branch' HEAD SHA for $release_repo." >&2
    exit 1
  fi
  if [[ "$remote_head" != "$commit" ]]; then
    echo "Local HEAD (${commit:0:12}) does not match $release_repo ($default_branch) HEAD (${remote_head:0:12}). Push this commit first." >&2
    exit 1
  fi

  tag_err_file=$(mktemp "${TMPDIR:-/tmp}/typepilot-gh-err.XXXXXX")
  tag_out=""
  set +e
  tag_out=$(gh api --include --silent "repos/$release_repo/git/ref/tags/v$version" 2>"$tag_err_file")
  tag_rc=$?
  set -e
  tag_err=$(cat "$tag_err_file")
  rm -f "$tag_err_file"
  if [[ "$tag_rc" -eq 0 ]]; then
    echo "Tag v$version already exists in $release_repo." >&2
    exit 1
  fi
  tag_status_line=$(printf '%s\n' "$tag_out" | awk 'NR==1 {sub(/\r$/, ""); print}')
  if [[ "$tag_rc" -ne 1 || ! "$tag_status_line" =~ ^HTTP/[0-9]+(\.[0-9]+)?[[:space:]]+404([[:space:]]|$) ]]; then
    echo "Could not check whether tag v$version already exists in $release_repo (exit $tag_rc): ${tag_err:-$tag_status_line}" >&2
    exit 1
  fi

  gh_out=""
  set +e
  gh_out=$(gh release view "v$version" --repo "$release_repo" 2>&1)
  gh_rc=$?
  set -e
  if [[ "$gh_rc" -eq 0 ]]; then
    echo "A release or draft for v$version already exists in $release_repo." >&2
    exit 1
  fi
  gh_diag=$(printf '%s' "$gh_out" | tr '[:upper:]' '[:lower:]' | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//')
  if [[ "$gh_rc" -ne 1 || "$gh_diag" != "release not found" ]]; then
    echo "Could not check whether release v$version already exists in $release_repo (exit $gh_rc): $gh_out" >&2
    exit 1
  fi
fi

[[ ! -L target ]] || { echo "Refusing symlinked target directory." >&2; exit 1; }
# Run local checks against the repo target directory before exporting signing and Sparkle variables.
CARGO_TARGET_DIR="$PWD/target" scripts/verify.sh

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
require_clean_worktree "Working tree became dirty during release build."

if [[ "$has_publish" -eq 0 ]]; then
  echo "Local release artifacts for v$version are staged under build/. Nothing was tagged, uploaded, or published."
  exit 0
fi

publish_cmd=(
  python3 "$release" --repo . publish-community "v$version"
  "--notes-file=$notes_path"
)
if [[ "$has_title" -eq 1 ]]; then
  publish_cmd+=("--title=$release_title")
fi
for asset_path in ${resolved_extra_assets[@]+"${resolved_extra_assets[@]}"}; do
  publish_cmd+=("--extra-asset=$asset_path")
done
if [[ "$dry_run" -eq 1 ]]; then
  publish_cmd+=(--dry-run)
fi
"${publish_cmd[@]}"
