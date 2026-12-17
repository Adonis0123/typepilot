# TypePilot

**English** · [简体中文](README.zh-CN.md)

TypePilot remembers the input source you choose for each app and switches back to it when you return. You can even use English in Chrome’s address bar and Chinese on web pages.

| Platform | Download | Release notes and SHA-256 | Source |
| --- | --- | --- | --- |
| Windows 11 x64 | [TypePilot-win-Setup.exe](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.2.0/TypePilot-win-Setup.exe) | [0.2.0 community preview](https://github.com/Adonis0123/typepilot/releases/tag/windows-v0.2.0) | [Windows](platforms/windows/) |
| macOS 14+ on Apple silicon | [TypePilot.dmg](https://github.com/Adonis0123/typepilot/releases/latest/download/TypePilot.dmg) | [Latest macOS release](https://github.com/Adonis0123/typepilot/releases/latest) | [Core](crates/core/) · [Settings](crates/panel/) |

The interface is in Simplified Chinese. A fresh installation starts without preset rules. Switching works offline and requires no browser extension.

## Windows

### Install and start at sign-in

1. Download the installer and its [SHA-256 checksum](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.2.0/TypePilot-win-Setup.exe.sha256). Open PowerShell in the download folder and run `Get-FileHash .\TypePilot-win-Setup.exe`. Compare the hashes ignoring letter case. Stop if they differ. This preview is self-signed, so Windows may show a SmartScreen warning. You do not need to install a root certificate.
2. Double-click `TypePilot-win-Setup.exe`. To start the tray app silently each time you sign in, select **登录 Windows 时自动在后台启动**. This is off on a fresh install. You can manage it later under **Settings → Apps → Startup**.
3. Choose **立即安装**. Setup installs TypePilot to `%LOCALAPPDATA%\Programs\TypePilot` for your account without administrator rights. By default it opens settings and adds a desktop shortcut. You can always reopen TypePilot from Start.

Run the installer again to update or repair. It preserves your rules, statistics, desktop shortcut preference and sign-in choice. Uninstall through **Installed apps**. Removing saved data is optional.

### Try Chrome with Microsoft Pinyin

1. Open **应用规则** (app rules). If Chrome is missing, use **添加应用** and search for `chrome.exe`.
2. Next to **地址栏** (address bar), select **用英文**. Next to **网页** (web page), select **用中文**.
3. Press `Ctrl+L` in Chrome, then type `ni` and a space without pressing Enter. The letters should stay in English. Repeat in a blank page text field to try Chinese input.

If a shortcut is missing, use the input source menu on the right of that row. Choose the Microsoft Pinyin entry ending in **英文** for the address bar or **中文** for web pages.

If you set only the address bar, the page follows the app rule, global setting or remembered choice, in that order. A remembered English choice can keep the page in English. With none of these, TypePilot restores the previous mode when you return to the page in the same window. Set both regions to **跟随应用** to turn off separate rules.

Chrome support is experimental. TypePilot uses Windows UI Automation to identify the focused control while Chrome is in front. We tested Microsoft Pinyin and the US keyboard on Windows 11 24H2. Other input methods remain unverified.

### Updates

Choose **检查更新…** from the tray to check now. TypePilot verifies the update signature and installer checksum before asking you to install it. You can check manually even if TypePilot checked automatically today.

**自动更新** is off by default. Once enabled, it checks on background starts after first use, such as at sign-in. It also checks when the PC wakes while TypePilot is running. Automatic checks run at most once every 24 hours. Opening settings from Start or the desktop does not trigger a check.

TypePilot skips automatic installation if settings are open. Otherwise, verified updates install automatically and restart TypePilot with your settings intact.

## macOS

The Community build is self-signed and has no Apple notarization. Verify the DMG against the SHA-256 on the release page. Quit any running preview, drag TypePilot to Applications, eject the disk image and open the installed app.

If macOS cannot verify the developer, review [Apple’s guidance](https://support.apple.com/en-us/102445) before allowing this app in **System Settings → Privacy & Security**. Stop if the checksum differs or macOS reports damage or malware.

![TypePilot on macOS showing separate Chrome address bar and web page rules](docs/images/typepilot.png)

The screenshot uses sample data. Open `TypePilot.app` to see settings on first launch.

Chrome address bar and web page rules are optional and experimental. Assigning either requires Accessibility access for the main app. Without access, TypePilot uses the app rule. If it cannot identify the region after access is granted, it leaves the current source unchanged. Set both regions to **跟随应用** to stop inspecting Chrome controls.

Switching pauses during secure input. Pinyin switching relies on private macOS interfaces. If the request cannot be sent, a temporary window may briefly take focus. Consider ignoring launcher apps.

### Updates

Community builds use [Sparkle](https://github.com/sparkle-project/Sparkle) with [GitHub Releases](https://github.com/Adonis0123/typepilot/releases). By default, the menu bar app checks daily, downloads in the background and installs on quit. Closing settings alone leaves the app running.

- Select **检查更新…** to check now. **自动更新** shows the installed version and last check time.
- Automatic downloads can be turned off independently. Disabling scheduled checks also turns off downloads. Re-enabling checks leaves downloads off until you select them again.
- Move the app out of the disk image into Applications before launching. TypePilot verifies both the feed and update archive. A rejected update leaves the existing version installed.

Ad-hoc previews have no update subscription.

## App rules and statistics

1. Choose **打开 TypePilot…** from the system tray on Windows or the menu bar on macOS.
2. Under **应用规则**, choose an input source next to an app. Microsoft Pinyin on Windows offers separate Chinese and English modes. Changes are saved immediately.
3. Switch away and back, then type the first character. You can still switch manually while using the app.

Choose **添加应用** to search by app name or, on Windows, by executable name such as `notepad.exe`. You can also choose an app from disk. Cancelling leaves the rules unchanged. The sidebar switch pauses or resumes switching. Closing settings leaves TypePilot running in the background. Choose **退出 TypePilot** to quit.

Automatic memory leaves an unfamiliar app alone. When you change the input source manually and leave the app, TypePilot remembers that choice. If the system removes that source, choose a new one manually. You can also set a fixed global source, override it per app, select **跟随全局** to remove an override, or select **忽略此应用** to leave an app alone.

**切换统计** (statistics) shows a seven-day trend, today's totals and all-time totals. Returning to the original source within five seconds counts as a correction. Estimated time saved is confirmed switches minus corrections, multiplied by the adjustable cost per switch (default 1.6 seconds). A system-reported switch does not prove that the first character was correct. TypePilot does not read what you type.

## Source and build

Both platforms share [rules, storage and switching decisions](crates/pilot/). The resident process runs independently of the settings window. The Rust toolchain is pinned in [rust-toolchain.toml](rust-toolchain.toml).

### Windows

[Resident](platforms/windows/core/) · [Chrome detection](platforms/windows/core/src/chrome.rs) · [Settings](platforms/windows/panel/) · [Installer and updates](platforms/windows/installer/) · [Windows 0.2.0 source](https://github.com/Adonis0123/typepilot/tree/windows-v0.2.0/platforms/windows)

Use Linux, WSL2 or macOS with rustup, Zig and Python 3. Run these commands from the repository root.

```sh
rustup target add x86_64-pc-windows-gnu
platforms/windows/build-windows.sh all
```

The script checks formatting, runs tests and Clippy, and creates an unsigned installer at `platforms/windows/build/releases/TypePilot-win-Setup.exe` with a SHA-256 file. WSL2 also runs the Windows test executables. Other hosts only cross-compile them. To install this local build for the current Windows account from WSL2, run `platforms/windows/install-local.sh --skip-build`.

For a silent install that starts only the tray app, use `TypePilot-win-Setup.exe --silent --background`. Add `--autostart` or `--no-autostart` to change the sign-in choice. Omit both flags to preserve it on upgrade.

### macOS

Use an Apple Silicon Mac with Command Line Tools and rustup. The Rust core uses native system APIs. An independent settings process uses [Native Shell](https://github.com/longbridge/nsh) 0.9.0.

```sh
scripts/verify.sh
scripts/package.sh
```

The local build creates `target/TypePilot.app` and `target/TypePilot-macOS.zip`. By default the ad-hoc bundle IDs end in `.adhoc`. Set `TYPEPILOT_SIGN_IDENTITY` for a fixed local signing identity. Both local builds omit Sparkle. See [community release checks](docs/acceptance.md#社区版发布前检查) for the distribution build.

See the [macOS test record](docs/acceptance.md) and the [Windows preview notes](https://github.com/Adonis0123/typepilot/releases/tag/windows-v0.2.0) for real typing tests.

## Local data

Rules and counters live in `Application Support/TypePilot/` under the user's Library on macOS, and in `%LOCALAPPDATA%\TypePilot\` on Windows. The settings and tray processes share `rules.json`. Only the resident process writes `state.json`. Both must be regular files. Invalid rules pause switching. An invalid state file pauses statistics writes until repaired.

macOS uses app defaults. Windows keeps the update preference, check time, verification record and downloaded installer in the `updates` subdirectory of its data folder. Update checks never send switching history, rules, window titles, URLs or typed content. The app stores per-app input choices and daily counters. It does not store window titles, URLs or typed content.

## Design and credits

- [Glossary](GLOSSARY.md) · [Specification](docs/spec.md) · [macOS architecture](docs/architecture/2026-12-15-macos.md) · [Updates](docs/architecture/2026-12-16-updates.md) · [Decisions](docs/adr/)
- [First-character verification](docs/research/2026-12-15-acceptance-design.md) · [Original research](docs/research/2026-12-15-findings.md)
- TypePilot uses [GPL-3.0-only](LICENSE). Foreground switching incorporates [MacIMEKitC](https://github.com/harukawu/MacIMEKit) under its [MIT license](vendor/MacIMEKitC/LICENSE). See [local modifications](vendor/MacIMEKitC/README.md).
- Community builds include the [Sparkle](https://github.com/sparkle-project/Sparkle) license. See also the [Rust dependency notices](Resources/ThirdPartyNotices.txt).
- [Windows third-party notices](platforms/windows/assets/ThirdPartyNotices.txt)
