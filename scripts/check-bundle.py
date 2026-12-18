"""Check the product-specific contract before signing an update archive."""

import hashlib
import os
import plistlib
import subprocess
from pathlib import Path


def require(condition, reason):
    if not condition:
        raise SystemExit(f"Release blocked: {reason}")


def inspect(app, name, identifier):
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    exe = app / "Contents/MacOS" / name
    require(info["CFBundleIdentifier"] == identifier, f"unexpected {name} bundle ID")
    require(info["CFBundleExecutable"] == name, f"unexpected {name} executable")
    require(exe.stat().st_mode & 0o111 == 0o111, f"{name} is missing distribution execute bits")
    require(subprocess.check_output(["lipo", "-archs", exe]).strip() == b"arm64",
            f"{name} must be built for Apple Silicon")
    libraries = subprocess.check_output(["otool", "-L", exe])
    require((b"@rpath/Sparkle.framework/" in libraries) == (name == "typepilot"),
            "only the resident app must link Sparkle")
    return info


def check():
    app = Path("build/app.noindex/TypePilot.app")
    panel = app / "Contents/Helpers/TypePilotPanel.app"
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    core = inspect(app, "typepilot", "app.typepilot.core")
    helper = inspect(panel, "typepilot-panel", "app.typepilot.panel")
    notices = (app / "Contents/Resources/ThirdPartyNotices.txt").read_bytes()
    digest = hashlib.sha256(Path("Cargo.lock").read_bytes()).hexdigest()
    require(notices == Path("platforms/macos/Resources/ThirdPartyNotices.txt").read_bytes() and
            f"Cargo.lock SHA-256 {digest}".encode() in notices.splitlines(),
            "refresh the third-party notices for the locked Rust dependencies")
    for key in ("CFBundleVersion", "CFBundleShortVersionString", "LSMinimumSystemVersion"):
        require(core[key] == helper[key], f"{key} must match in both apps")
    require(core["LSUIElement"] and not helper["LSUIElement"], "incorrect app activation policy")
    require(not any(k.startswith("SU") for k in helper), "the panel must not subscribe to updates")
    require(core.get("SUPublicEDKey") == os.environ["MACOS_APP_SPARKLE_PUBLIC_KEY"],
            "update key mismatch")
    require(core.get("SUFeedURL") ==
            "https://github.com/Adonis0123/typepilot/releases/latest/download/appcast.xml",
            "incorrect update channel")
    for key in ("SUEnableAutomaticChecks", "SUAutomaticallyUpdate", "SUAllowsAutomaticUpdates",
                "SURequireSignedFeed", "SUVerifyUpdateBeforeExtraction"):
        require(core.get(key) is True, f"missing or disabled {key}")
    require(core.get("SUScheduledCheckInterval") == 86400 and core.get("SUEnableSystemProfiling") is False,
            "unexpected update schedule or system profiling")
    exceptions = []
    for exe in app.rglob("*"):
        if exe.is_symlink() or not exe.is_file() or not os.access(exe, os.X_OK):
            continue
        if b"Mach-O" not in subprocess.check_output(["file", "-b", exe]):
            continue
        raw = subprocess.check_output(["codesign", "-d", "--entitlements", "-", "--xml", exe],
                                      stderr=subprocess.DEVNULL)
        if raw and plistlib.loads(raw).get("com.apple.security.cs.disable-library-validation"):
            exceptions.append(exe.relative_to(app).as_posix())
    require(exceptions == ["Contents/MacOS/typepilot"],
            f"unexpected library validation exceptions: {exceptions}")
    print("TypePilot bundle, Sparkle defaults and signing entitlements verified.")


if __name__ == "__main__":
    check()
