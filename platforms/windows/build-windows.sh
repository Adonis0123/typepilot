#!/usr/bin/env bash
set -euo pipefail

WIN_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$WIN_DIR/../.." && pwd)"
TARGET="x86_64-pc-windows-gnu"
MODE="${1:-all}"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target/windows}"
mkdir -p "$CARGO_TARGET_DIR"
TMP_WRAPPER_DIR="$CARGO_TARGET_DIR/.tp-zig-wrappers"
mkdir -p "$TMP_WRAPPER_DIR"
export ZIG_GLOBAL_CACHE_DIR="${ZIG_GLOBAL_CACHE_DIR:-${TMPDIR:-/tmp}/tp-win-zig-cache}"

# Panic messages retain source paths even with symbols stripped.
if [[ "$MODE" == release ]]; then
    encoded="${CARGO_ENCODED_RUSTFLAGS:-}"
    if [[ -z "$encoded" && -n "${RUSTFLAGS:-}" ]]; then
        read -ra flags <<< "$RUSTFLAGS"
        printf -v encoded '%s\037' "${flags[@]}"
        encoded="${encoded%$'\037'}"
    fi
    for mapping in "$HOME=user" "${CARGO_HOME:-$HOME/.cargo}=cargo" \
        "${RUSTUP_HOME:-$HOME/.rustup}=rustup" "$REPO_ROOT=." "$CARGO_TARGET_DIR=target"; do
        encoded="${encoded:+$encoded$'\037'}--remap-path-prefix=$mapping"
    done
    export CARGO_ENCODED_RUSTFLAGS="$encoded"
fi

LINKER_WRAPPER="$TMP_WRAPPER_DIR/zig-cc-windows-gnu.py"
cat > "$LINKER_WRAPPER" <<'PY'
#!/usr/bin/env python3
import os
import shutil
import subprocess
import sys

raw_args = []
for arg in sys.argv[1:]:
    if arg.startswith("@") and os.path.isfile(arg[1:]):
        with open(arg[1:], "r", encoding="utf-8") as handle:
            for line in handle:
                raw_args.append(line.rstrip("\r\n"))
    else:
        raw_args.append(arg)

DROP_EXACT = {
    "-nodefaultlibs",
    "-Wl,--disable-auto-image-base",
    "-Wl,--large-address-aware",
    "-Wl,-O1",
    "-lgcc",
    "-lgcc_s",
    "-l:libpthread.a",
    "-lmsvcrt",
    "-lmingwex",
    "-lmingw32",
    "-Wl,-Bstatic",
    "-Wl,-Bdynamic",
}

filtered = []
for arg in raw_args:
    if arg == "-lgcc_eh":
        filtered.append("-lunwind")
        continue
    if arg in DROP_EXACT:
        continue
    if os.path.basename(arg) in ("crt2.o", "dllcrt2.o"):
        continue
    filtered.append(arg)

if shutil.which("zig"):
    zig_cmd = ["zig", "cc", "-target", "x86_64-windows-gnu"]
else:
    zig_cmd = ["uvx", "--from", "ziglang", "python-zig", "cc", "-target", "x86_64-windows-gnu"]

sys.exit(subprocess.call(zig_cmd + filtered))
PY
chmod +x "$LINKER_WRAPPER"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$LINKER_WRAPPER"

# Provide `x86_64-w64-mingw32-dlltool` via Zig so `raw-dylib` crates link without mingw-w64 installed.
if ! command -v x86_64-w64-mingw32-dlltool >/dev/null 2>&1; then
    cat > "$TMP_WRAPPER_DIR/x86_64-w64-mingw32-dlltool" <<'SH'
#!/usr/bin/env bash
if command -v zig >/dev/null 2>&1; then
    exec zig dlltool "$@"
else
    exec uvx --from ziglang python-zig dlltool "$@"
fi
SH
    chmod +x "$TMP_WRAPPER_DIR/x86_64-w64-mingw32-dlltool"
    ln -sf "$TMP_WRAPPER_DIR/x86_64-w64-mingw32-dlltool" "$TMP_WRAPPER_DIR/dlltool"
    export PATH="$TMP_WRAPPER_DIR:$PATH"
fi

cd "$WIN_DIR"

run_fmt() {
    cargo fmt --all -- --check
    # The shared Windows resource generator is included by build scripts.
    rustfmt --edition 2024 --check common/rsrc_coff.rs
}

run_clippy() {
    cargo clippy --locked --workspace --all-targets --target "$TARGET" --no-deps -- -D warnings
}

# Cargo reports exactly which harnesses belong to this build. Globbing
# target/debug/deps can run old binaries or miss the panel and installer.
test_windows() {
    cargo test --locked "$@" --target "$TARGET" --no-run --message-format=json-render-diagnostics |
        python3 -c '
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile

artifacts = {
    pathlib.Path(event["executable"])
    for event in map(json.loads, sys.stdin)
    if event["reason"] == "compiler-artifact"
    and event["profile"]["test"] and event.get("executable")
}
if not artifacts:
    sys.exit("No Windows test harnesses found. Check Cargo test targets.")
if not (shutil.which("cmd.exe") and shutil.which("wslpath")):
    print("Windows execution skipped (cross-build only). Run in WSL to exercise native tests.")
    sys.exit(0)
temp = subprocess.check_output(
    ["cmd.exe", "/d", "/c", "echo %TEMP%"], stdin=subprocess.DEVNULL,
    stderr=subprocess.DEVNULL, timeout=10, text=True
).strip()
if not temp or temp == "%TEMP%":
    sys.exit("Windows TEMP is unavailable. Set TEMP and retry.")
base = subprocess.check_output(["wslpath", "-u", temp], text=True, timeout=10).strip()
with tempfile.TemporaryDirectory(prefix="tp-win-tests-", dir=base) as run_dir:
    for binary in sorted(artifacts):
        print("Windows tests:", binary.name, flush=True)
        path = shutil.copy2(binary, run_dir)
        subprocess.run([path], cwd=run_dir, stdin=subprocess.DEVNULL, timeout=30, check=True)
'
}

run_test() {
    cargo test --locked --workspace
    cargo test --locked --manifest-path "$REPO_ROOT/Cargo.toml" -p pilot
    test_windows --workspace
    test_windows --manifest-path "$REPO_ROOT/Cargo.toml" -p pilot
}

run_build() {
    local rel_dir="$CARGO_TARGET_DIR/$TARGET/release"
    local payload="$rel_dir"
    cargo build --locked \
        -p typepilot-windows-core \
        -p typepilot-windows-panel \
        --release --target "$TARGET"

    if [[ "$MODE" == release ]]; then
        python3 sign-release.py payload "$rel_dir"
        payload="$rel_dir/community"
    fi

    TYPEPILOT_PAYLOAD_DIR="$payload" cargo build --locked \
        -p typepilot-windows-installer \
        --release --target "$TARGET"

    local core_exe="$payload/typepilot.exe"
    local panel_exe="$payload/typepilot-panel.exe"
    local setup_exe="$payload/TypePilot-win-Setup.exe"
    if [[ "$MODE" == release ]]; then
        python3 sign-release.py installer "$rel_dir"
    else
        cp -f "$rel_dir/typepilot-setup.exe" "$setup_exe"
    fi

    mkdir -p "$WIN_DIR/build/releases"
    local dest="$WIN_DIR/build/releases/TypePilot-win-Setup.exe"
    cp -f "$setup_exe" "$dest"
    python3 - "$dest" "$MODE" "$payload" <<'PYTHON'
import hashlib
from pathlib import Path
import sys
exe = Path(sys.argv[1])
digest = hashlib.sha256(exe.read_bytes()).hexdigest()
exe.with_suffix(".exe.sha256").write_text(f"{digest}  {exe.name}\n", encoding="ascii")
manifest = exe.with_name("TypePilot-win-Update.json")
if sys.argv[2] == "release":
    manifest.write_bytes((Path(sys.argv[3]) / manifest.name).read_bytes())
else:
    # Never pair a previous signed manifest with an unsigned developer build.
    manifest.unlink(missing_ok=True)
print(f"SHA-256  {digest}")
PYTHON

    echo "Built Windows release binaries & self-contained Setup installer:"
    ls -lh "$core_exe" "$panel_exe" "$setup_exe" "$WIN_DIR/build/releases/TypePilot-win-Setup.exe"
}

case "$MODE" in
    fmt) run_fmt ;;
    clippy) run_clippy ;;
    test) run_test ;;
    build|release) run_build ;;
    all)
        run_fmt
        run_test
        run_clippy
        run_build
        ;;
    *)
        echo "Usage: $0 [all|fmt|test|clippy|build|release]" >&2
        exit 2
        ;;
esac
