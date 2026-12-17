#!/usr/bin/env bash
set -euo pipefail

WIN_DIR="$(cd "$(dirname "$0")" && pwd)"
if [[ $# -gt 1 || ($# -eq 1 && $1 != --skip-build) ]]; then
    echo "Usage: $0 [--skip-build]" >&2
    exit 2
fi
if [[ $# -eq 0 ]]; then
    "$WIN_DIR/build-windows.sh" build
fi

cd "$WIN_DIR/build/releases"
setup=TypePilot-win-Setup.exe
if [[ ! -f "$setup" || ! -f "$setup.sha256" ]]; then
    echo "Missing installer or checksum. Run platforms/windows/build-windows.sh build." >&2
    exit 1
fi
read -r digest filename < "$setup.sha256"
if [[ ! $digest =~ ^[0-9a-f]{64}$ || $filename != "$setup" ]]; then
    echo "Invalid checksum file. Rebuild the installer." >&2
    exit 1
fi
printf '%s  %s\n' "$digest" "$setup" | sha256sum -c -

# Keep paths out of the command text. Never overwrite a different download.
export TP_SOURCE="$PWD/$setup" TP_EXPECTED="$digest"
export WSLENV="TP_SOURCE/p:TP_EXPECTED:${WSLENV:-}"
timeout 60s powershell.exe -NoProfile -NonInteractive -Command '
$ErrorActionPreference = "Stop"
$name = "TypePilot-win-Setup.exe"
$downloads = Join-Path $env:USERPROFILE "Downloads"
[void][IO.Directory]::CreateDirectory($downloads)
$setup = Join-Path $downloads $name
function Test-InstallerFile([string]$file) {
    $item = Get-Item -LiteralPath $file -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Installer path is not a regular file. Check Downloads."
    }
    return (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -eq $env:TP_EXPECTED
}
if ((Test-Path -LiteralPath $setup) -and !(Test-InstallerFile $setup)) {
    $setup = Join-Path $downloads ("TypePilot-win-Setup-" + $env:TP_EXPECTED.Substring(0,12) + ".exe")
}
if (!(Test-Path -LiteralPath $setup)) {
    [IO.File]::Copy($env:TP_SOURCE, $setup, $false)
}
if (!(Test-InstallerFile $setup)) { throw "Installer checksum mismatch. Rebuild and retry." }

$p = Start-Process -FilePath $setup -ArgumentList @("--silent", "--background") -PassThru
if (!$p.WaitForExit(30000)) { throw "Setup timed out. Check the running installer." }
if ($p.ExitCode -ne 0) { throw ("Setup failed. Open the installer for details. Exit code " + $p.ExitCode) }

$dir = Join-Path $env:LOCALAPPDATA "Programs\TypePilot"
foreach ($name in "typepilot.exe","typepilot-panel.exe","uninstall.exe","TypePilot.ico") {
    if (!(Test-Path -LiteralPath (Join-Path $dir $name) -PathType Leaf)) { throw ("Missing " + $name) }
}
$start = Join-Path ([Environment]::GetFolderPath("Programs")) "TypePilot.lnk"
if (!(Test-Path -LiteralPath $start -PathType Leaf)) { throw "Start menu shortcut missing." }
$reg = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TypePilot"
if ((Get-ItemProperty -LiteralPath $reg).InstallLocation -ne $dir) { throw "Wrong install location." }
$core = Join-Path $dir "typepilot.exe"
$running = Get-Process -Name typepilot -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $core }
if (!$running) { throw "Resident did not start. Open TypePilot from the Start menu." }
Write-Output ("Verified and installed " + [IO.Path]::GetFileName($setup))
' </dev/null | tr -d '\r'
