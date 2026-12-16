"""Prepare the app icon and the checksum-pinned Sparkle binary distribution."""

import hashlib
import subprocess
import tempfile
from pathlib import Path

# https://github.com/sparkle-project/Sparkle/blob/2.10.0/Package.swift
VERSION = "2.10.0"
SHA256 = "17e28312b8e18ab7cdbbe09a6fb28cc55a5479ec6c371dbc07cdecd2a14fd959"
URL = f"https://github.com/sparkle-project/Sparkle/releases/download/{VERSION}/Sparkle-for-Swift-Package-Manager.zip"


def run(*args):
    subprocess.run(args, check=True)


def prepare():
    build = Path("build")
    cache = build / f"Sparkle-{VERSION}.zip"
    sdk = build / "Sparkle.noindex"
    if any(p.is_symlink() for p in (build, cache, sdk, Path("target"))):
        raise SystemExit("Refusing symlinked build paths. Use a clean checkout.")
    build.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=build) as temp:
        stage = Path(temp)
        archive = stage / "Sparkle.zip"
        if cache.exists():
            archive.write_bytes(cache.read_bytes())
        else:
            run("curl", "-fsSL", "--proto", "=https", "--proto-redir", "=https",
                "--max-time", "120", "--retry", "2", "-o", archive, URL)
        if hashlib.sha256(archive.read_bytes()).hexdigest() != SHA256:
            raise SystemExit(f"Sparkle checksum mismatch. Discard {cache} and retry.")
        run("ditto", "-x", "-k", archive, stage / "sdk")
        if sdk.exists():
            sdk.rename(stage / "old")
        (stage / "sdk").rename(sdk)
        archive.replace(cache)
    Path("target").mkdir(exist_ok=True)
    run("swift", "scripts/icon.swift", "target/TypePilot.iconset")
    run("iconutil", "-c", "icns", "target/TypePilot.iconset", "-o", "target/TypePilot.icns")


if __name__ == "__main__":
    prepare()
