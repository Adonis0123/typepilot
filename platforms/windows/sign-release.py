"""Build a Windows community release without modifying Cargo's cached binaries."""

import hashlib
import json
import os
from pathlib import Path
import ssl
import subprocess
import sys
import tempfile
import time
import tomllib

WINDOWS = Path(__file__).resolve().parent
SETUP = "TypePilot-win-Setup.exe"
MANIFEST = "TypePilot-win-Update.json"
TSA = "http://timestamp.digicert.com"


def run(*args, timeout=60):
    result = subprocess.run(
        args, stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout
    )
    if result.returncode:
        # TSA diagnostics can include machine-specific proxy settings.
        raise SystemExit(f"{args[0]} {args[1]} failed. Check tools, credentials and network.")
    return result.stdout


def keys():
    if not os.environ.get("TYPEPILOT_SIGN_DIR"):
        raise SystemExit("Set TYPEPILOT_SIGN_DIR to the private Windows signing directory.")
    folder = Path(os.environ["TYPEPILOT_SIGN_DIR"]).resolve(strict=True)
    for name in ("signing.key", "updates.key"):
        path = (folder / name).resolve(strict=True)
        if path.is_relative_to(WINDOWS.parents[1]) or path.stat().st_mode & 0o077:
            raise SystemExit("Keep private keys outside the repository with owner-only permissions.")
    public = run(
        "openssl", "pkey", "-in", folder / "updates.key", "-pubout", "-outform", "DER"
    )
    pinned = bytes.fromhex((WINDOWS / "installer/src/update/public-key.txt").read_text())
    if len(pinned) != 32 or public != bytes.fromhex("302a300506032b6570032100") + pinned:
        raise SystemExit("The update key does not match the Windows updater's public key.")
    return folder


def sign(source, destination, folder):
    destination.parent.mkdir(parents=True, exist_ok=True)
    cert = folder / "signing.crt"
    with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
        signed = Path(temp) / "signed.exe"
        stamped = Path(temp) / "timestamped.exe"
        run(
            "osslsigncode", "sign", "-certs", cert, "-key", folder / "signing.key",
            "-n", "TypePilot", "-h", "sha256", "-in", source, "-out", signed,
        )
        # Only the timestamping step uses the network. It has no key argument.
        run("osslsigncode", "add", "-ts", TSA, "-h", "sha256", "-in", signed, "-out", stamped)
        result = run(
            "osslsigncode", "verify", "-CAfile", cert,
            "-TSA-CAfile", ssl.get_default_verify_paths().cafile,
            "-in", stamped,
        )
        if b"Timestamp Server Signature verification: ok" not in result or b"Signature verification: ok" not in result:
            raise SystemExit("Signature or timestamp verification failed.")
        stamped.replace(destination)
    print(f"Verified Authenticode and RFC 3161 timestamp for {destination.name}")


def metadata(folder, package):
    workspace = tomllib.loads((WINDOWS / "Cargo.toml").read_text())["workspace"]
    digest = hashlib.sha256(package.read_bytes()).hexdigest()
    issued = int(time.time())
    signed = json.dumps({
        "product": "TypePilot", "platform": "windows-x64", "channel": "community",
        "version": workspace["package"]["version"], "filename": SETUP,
        "size": package.stat().st_size, "sha256": digest,
        "issued": issued, "expires": issued + 180 * 86400,
    }, sort_keys=True, separators=(",", ":"))
    with tempfile.TemporaryDirectory(dir=package.parent) as temp:
        data = Path(temp) / "manifest"
        sig = Path(temp) / "signature"
        public = Path(temp) / "verification.pub"
        data.write_bytes(signed.encode())
        run(
            "openssl", "pkeyutl", "-sign", "-rawin", "-inkey", folder / "updates.key",
            "-in", data, "-out", sig,
        )
        run("openssl", "pkey", "-in", folder / "updates.key", "-pubout", "-out", public)
        run(
            "openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-inkey", public,
            "-in", data, "-sigfile", sig,
        )
        doc = {"signed": signed, "signature": sig.read_bytes().hex()}
        package.with_name(MANIFEST).write_text(json.dumps(doc) + "\n", encoding="ascii")


def main():
    stage, release = sys.argv[1:]
    root = Path(release).resolve(strict=True)
    folder = keys()
    if stage == "payload":
        for exe in ("typepilot.exe", "typepilot-panel.exe"):
            sign(root / exe, root / "community" / exe, folder)
    elif stage == "installer":
        package = root / "community" / SETUP
        sign(root / "typepilot-setup.exe", package, folder)
        metadata(folder, package)
    else:
        raise SystemExit("Use build-windows.sh release.")


if __name__ == "__main__":
    main()
