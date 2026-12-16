#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
unset MACOS_APP_SPARKLE_PUBLIC_KEY TYPEPILOT_SPARKLE_PUBLIC_KEY
cargo fmt --all -- --check
cargo test --locked --workspace --release
cargo clippy --locked --workspace --all-targets --release --no-deps -- -D warnings
cargo bench --locked -p pilot --bench rules
clang -Ivendor/MacIMEKitC -Wno-deprecated-declarations spikes/focus.c vendor/MacIMEKitC/MacIMEKitC.c \
    -framework Carbon -framework ApplicationServices -o target/focus-probe
target/focus-probe
clang -Ivendor/MacIMEKitC -Wno-deprecated-declarations -fblocks spikes/reply.c \
    -framework Carbon -framework ApplicationServices -o target/reply-probe
target/reply-probe
clang -fobjc-arc -O2 -Wno-deprecated-declarations -Inative -Ivendor/MacIMEKitC \
    spikes/selection.m vendor/MacIMEKitC/MacIMEKitC.c -framework Cocoa -framework Carbon -o target/selection-fixtures
target/selection-fixtures
clang -fobjc-arc -O2 spikes/handoff.m -framework Cocoa -framework Carbon -o target/handoff-fixtures
target/handoff-fixtures
clang -fobjc-arc -O2 spikes/regions.m -framework Cocoa -o target/region-fixtures
target/region-fixtures
spikes/mac.sh --build-only
clang -fobjc-arc -O2 spikes/chrome.m -framework Cocoa -framework Carbon -o target/chrome-probe
echo 'Offline checks passed. The typing and Chrome probes have only been compiled.'
