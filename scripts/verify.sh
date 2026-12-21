#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
unset MACOS_APP_SPARKLE_PUBLIC_KEY TYPEPILOT_SPARKLE_PUBLIC_KEY
python3 scripts/check-guardrails.py
cargo fmt --all -- --check
cargo test --locked --workspace --release
cargo clippy --locked --workspace --all-targets --release --no-deps -- -D warnings
cargo bench --locked -p pilot --bench rules

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo 'Offline Rust checks passed. Native macOS Clang/AppKit probes skipped on non-Darwin host.'
    exit 0
fi

clang -Iplatforms/macos/vendor/MacIMEKitC -Wno-deprecated-declarations \
    platforms/macos/spikes/focus.c platforms/macos/vendor/MacIMEKitC/MacIMEKitC.c \
    -framework Carbon -framework ApplicationServices -o target/focus-probe
target/focus-probe
clang -Iplatforms/macos/vendor/MacIMEKitC -Wno-deprecated-declarations -fblocks \
    platforms/macos/spikes/reply.c \
    -framework Carbon -framework ApplicationServices -o target/reply-probe
target/reply-probe
clang -fobjc-arc -O2 -Wno-deprecated-declarations \
    -Iplatforms/macos/native -Iplatforms/macos/vendor/MacIMEKitC \
    platforms/macos/spikes/selection.m platforms/macos/vendor/MacIMEKitC/MacIMEKitC.c \
    -framework Cocoa -framework Carbon -framework ServiceManagement -o target/selection-fixtures
target/selection-fixtures
clang -fobjc-arc -O2 platforms/macos/spikes/handoff.m \
    -framework Cocoa -framework Carbon -o target/handoff-fixtures
target/handoff-fixtures
clang -fobjc-arc -O2 platforms/macos/spikes/regions.m \
    -framework Cocoa -o target/region-fixtures
target/region-fixtures
platforms/macos/spikes/mac.sh --build-only
clang -fobjc-arc -O2 platforms/macos/spikes/chrome.m \
    -framework Cocoa -framework Carbon -o target/chrome-probe
echo 'Offline checks passed. The typing and Chrome probes have only been compiled.'
