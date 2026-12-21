"""Fail fast on architecture, privacy and hygiene rules that grep and manifests can prove.

Each failure names the rule and how to fix it. Allowlists below are the reviewed
exceptions; adding to one is a design decision, not a lint fix.
"""

import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
failures = []


def fail(rule, detail, fix):
    failures.append(f"[{rule}] {detail}\n    fix: {fix}")


def tracked(*patterns):
    out = subprocess.run(
        ["git", "ls-files", "-co", "--exclude-standard", "--", *patterns],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout.split()
    return [ROOT / p for p in out if (ROOT / p).is_file()]


def deps(manifest):
    data = tomllib.loads(manifest.read_text())
    tables = [data.get("dependencies", {})]
    tables += [t.get("dependencies", {}) for t in data.get("target", {}).values()]
    return {name for table in tables for name in table}


# The always-running core must stay small and never load a UI framework or async runtime;
# the panel is a separate process that exits when closed, so it can use them.
RUNTIME_DEPS = {
    "crates/pilot/Cargo.toml": {"serde", "serde_json", "libc"},
    "platforms/macos/core/Cargo.toml": {"pilot"},
    "platforms/windows/core/Cargo.toml": {"pilot", "typepilot-win-common"},
    "platforms/windows/common/Cargo.toml": {"pilot"},
}
for manifest, allowed in RUNTIME_DEPS.items():
    extra = deps(ROOT / manifest) - allowed
    if extra:
        fail("resident-deps", f"{manifest} depends on {sorted(extra)}",
             "keep UI frameworks and async runtimes in the panel crates; "
             "if the dependency is truly needed, update RUNTIME_DEPS in this script in the same change")

# Platform shells share only crates/pilot, so a change on one platform cannot break the other.
for this, other in (("macos", "windows"), ("windows", "macos")):
    for manifest in tracked(f"platforms/{this}/**/Cargo.toml", f"platforms/{this}/Cargo.toml"):
        if f"platforms/{other}" in manifest.read_text() or f"../{other}" in manifest.read_text():
            fail("platform-split", f"{manifest.relative_to(ROOT)} references platforms/{other}",
                 "move shared logic into crates/pilot instead of depending across platforms")

SOURCES = tracked("platforms/**/*.rs", "platforms/**/*.m", "platforms/**/*.h", "platforms/**/*.c",
                  "crates/**/*.rs")

# Privacy: never read window titles, URLs or typed text; never force Chrome's full accessibility tree.
PRIVACY = re.compile(
    r"GetWindowText|InternalGetWindowText|ValuePattern|kAXTitleAttribute|\"AXTitle\"|kAXURLAttribute|"
    r"\"AXURL\"|kAXValueAttribute|\"AXValue\"|\"AXDocument\"|kAXSelectedText|AXEnhancedUserInterface|"
    r"AXManualAccessibility"
)
# Blocking calls into other processes need a timeout; plain SendMessageW is only for our own windows.
BLOCKING_SEND = re.compile(r"\bSendMessageW\s*\(")
OWN_WINDOW_SENDS = {
    "platforms/windows/installer/src/gui.rs",
    "platforms/windows/installer/src/ffi.rs",
    "platforms/windows/common/src/apps.rs",
    "platforms/windows/common/src/ffi.rs",
}
# No polling: sleeping is only allowed in bounded retries and the installer.
SLEEP = re.compile(r"thread::sleep|\busleep\s*\(|\bSleep\s*\(")
BOUNDED_SLEEPS = {
    "crates/pilot/src/store/windows.rs",
    "platforms/macos/native/panel.m",
    "platforms/windows/installer/src/files.rs",
    "platforms/windows/installer/src/install.rs",
}

for path in SOURCES:
    rel = path.relative_to(ROOT).as_posix()
    if "/spikes/" in rel or "/vendor/" in rel:
        continue
    text = path.read_text(errors="replace")
    for n, line in enumerate(text.splitlines(), 1):
        if m := PRIVACY.search(line):
            fail("privacy", f"{rel}:{n} uses {m.group(0)}",
                 "identify focus by role, class or process only; window titles, URLs and typed text "
                 "must never be read or stored")
        if BLOCKING_SEND.search(line) and rel not in OWN_WINDOW_SENDS:
            fail("ipc-timeout", f"{rel}:{n} calls SendMessageW without a timeout",
                 "use SendMessageTimeoutW with SMTO_ABORTIFHUNG and a bounded timeout")
        if SLEEP.search(line) and rel not in BOUNDED_SLEEPS:
            fail("no-polling", f"{rel}:{n} sleeps",
                 "react to a system event or a one-shot timer instead of sleeping or polling")

# Documents must not leak the maintainer's machine layout.
ABSOLUTE = re.compile(r"/Users/[A-Za-z0-9._-]+/|/home/[A-Za-z0-9._-]+/|[A-Za-z]:\\\\?Users\\\\?[A-Za-z]")
LINK = re.compile(r"\]\(([^)#\s]+)(?:#[^)]*)?\)")
for doc in tracked("*.md", "**/*.md"):
    rel = doc.relative_to(ROOT).as_posix()
    text = doc.read_text()
    for n, line in enumerate(text.splitlines(), 1):
        if ABSOLUTE.search(line):
            fail("doc-paths", f"{rel}:{n} contains a local absolute path",
                 "use a repository-relative path or an environment variable")
        for target in LINK.findall(line):
            if re.match(r"[a-z]+:", target):
                continue
            if not (doc.parent / target).exists():
                fail("doc-links", f"{rel}:{n} links to missing {target}",
                     "fix the link or remove the sentence that depends on the deleted file")

# GPL-3.0 lets us borrow code only if its source and license notice stay with it.
for vendor in sorted((ROOT / "platforms").glob("*/vendor/*")):
    if vendor.is_dir():
        for required in ("LICENSE", "README.md"):
            if not (vendor / required).is_file():
                fail("vendor-license", f"{vendor.relative_to(ROOT)} has no {required}",
                     "add the upstream license and a README naming the source and changes")
for notices in ("platforms/macos/Resources/ThirdPartyNotices.txt", "platforms/windows/assets/ThirdPartyNotices.txt"):
    if not (ROOT / notices).is_file():
        fail("vendor-license", f"{notices} is missing", "restore the third-party notices shipped with the app")

if failures:
    print("\n".join(failures))
    sys.exit(f"check-guardrails: {len(failures)} failure(s)")
print("check-guardrails: ok")
