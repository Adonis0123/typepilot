# TypePilot

**English** · **[简体中文（推荐中文用户阅读）](README.zh-CN.md)**

**Per-app input source switcher for Windows 11 and macOS. Use English in Chrome’s address bar and Chinese on web pages, with no browser extension.**

![Typing English in Chrome’s address bar, then Chinese in a web page field, with TypePilot switching the input source](docs/images/demo.gif)

Real macOS screen capture with Chinese captions. The address bar is set to ABC and the page uses Pinyin. No input source switch key was pressed.

- **Native Rust core, minimal overhead**: The resident process runs without a UI framework (~1.4 MiB private working set on Windows, ~15 MB on macOS, zero polling, 0% idle CPU). Closing the settings window frees the UI process memory.
- **Chrome address bar vs. web pages**: Uses native accessibility / UI Automation on demand. No browser extension is required, and it never enables Chrome’s full web DOM accessibility tree.
- **Reliable first-character input**: Handles macOS Pinyin false switching and Windows Microsoft Pinyin mode snap-back, verified with real keystroke tests.
- **Auto-memory that respects manual switches**: Remembers what you manually picked per app when you leave, and never fights you while you stay in the app.
- **Offline, local-only, GPL-3.0 open source**: Stores only per-app rules and daily counters in local JSON files. Never stores or uploads window titles, URLs, or typed content.

## Download

| Platform | Download | Release notes and checksum | Source |
| --- | --- | --- | --- |
| Windows 11 x64 | [TypePilot-win-Setup.exe](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.3.0/TypePilot-win-Setup.exe) (16.2 MB) | [0.3.0 community preview](https://github.com/Adonis0123/typepilot/releases/tag/windows-v0.3.0) · [SHA-256](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.3.0/TypePilot-win-Setup.exe.sha256) | [Windows](platforms/windows/) |
| macOS 14+ on Apple silicon | [TypePilot.dmg](https://github.com/Adonis0123/typepilot/releases/latest/download/TypePilot.dmg) (10.0 MB) | [Latest macOS release](https://github.com/Adonis0123/typepilot/releases/latest) | [Core](platforms/macos/core/) · [Settings](platforms/macos/panel/) |

> The settings interface is currently in Simplified Chinese only. A fresh installation starts without preset rules. Switching works offline and requires no browser extension. Community builds are self-signed; verify the SHA-256 checksum before installing.

<details>
<summary>Checksum verification and self-signed install notes (Windows SmartScreen / macOS Gatekeeper)</summary>

#### Windows

Download the [installer](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.3.0/TypePilot-win-Setup.exe) and its [SHA-256 checksum](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.3.0/TypePilot-win-Setup.exe.sha256). Open PowerShell in the download folder and run this command:

```powershell
Get-FileHash .\TypePilot-win-Setup.exe
```

Compare the hash with the checksum file, ignoring letter case. Stop if they differ. The preview is self-signed, so Windows may show a SmartScreen warning. You do not need to install a root certificate.

#### macOS

The Community build is self-signed and not notarized by Apple. On macOS 15 and later, the disk image (`TypePilot.dmg`) is unsigned while `TypePilot.app` is self-signed, so you normally approve the app once at first launch. Depending on the macOS version, the disk image may be blocked too.

Download `TypePilot.dmg` directly from the [release page](https://github.com/Adonis0123/typepilot/releases/latest) in **Safari or Chrome**. Avoid saving it in sandboxed Mac App Store versions of Feishu or WeChat: they may set quarantine flag `0x0004`, which can block opening with `-10810` or `Operation not permitted` even after **Open Anyway**. If that happens, download again in your browser.

Before opening, verify `TypePilot.dmg` against `SHA256SUMS.txt` on the [release page](https://github.com/Adonis0123/typepilot/releases/latest) (an offline guide `Help 安装帮助.html` is bundled inside the disk image):

```sh
shasum -a 256 "$HOME/Downloads/TypePilot.dmg"
```

**Stop and delete the file** if the checksum differs or macOS reports damage or malware.

1. Open `TypePilot.dmg`, drag `TypePilot.app` into **Applications**, and eject the disk image.
2. Launch `TypePilot.app` from Applications. When macOS says it cannot verify the app, click **Done**. After confirming the source and checksum, open **System Settings → Privacy & Security**, scroll to **Security**, click **Open Anyway** next to **TypePilot**, and confirm. If macOS blocks the disk image too, approve it the same way. See [Apple’s guidance](https://support.apple.com/en-us/102445).

</details>

## Windows

### Install and start at sign-in

Before installing, expand **Checksum verification and self-signed install notes** above to verify the SHA-256 checksum.

1. Double-click `TypePilot-win-Setup.exe`.
2. To start TypePilot in the background when you sign in, select the **middle checkbox**. It is off by default. The first checkbox adds a desktop shortcut. The last opens settings after installation.
3. At the bottom of the installer, click the **left button** to install TypePilot for your account. No administrator rights are required.

TypePilot installs in `%LOCALAPPDATA%\Programs\TypePilot`. To change your sign-in preference later, open TypePilot from Start, select **Settings** (the gear in the sidebar) and use the **first switch**. If Windows has disabled the startup entry, use the button in that row to open **Startup apps** and enable TypePilot there.

Run the installer again to update or repair. It preserves your rules, statistics, desktop shortcut preference and sign-in choice. Uninstall through **Installed apps**. Removing saved data is optional.

### Try Chrome with Microsoft Pinyin

1. Open TypePilot and select the **grid icon** in the sidebar. Find **Google Chrome**. If it is missing, click **+** at the top right and search for `chrome.exe`.
2. Under Chrome, click the button beside the **magnifying glass** to use English in the address bar.
3. Click the button that appears beside the **globe** to use Chinese on web pages.

If a button is missing, open the menu on the right of that row. Of the two Microsoft Pinyin entries, the **first** enables Chinese and the **second** enables English.

**Test the result.** In Chrome, press `Ctrl+L` and type `ni` followed by a space. The letters should stay in English. Without pressing Enter, click an empty text field on a web page and repeat. Microsoft Pinyin should now produce Chinese text.

If you set only the address bar, the page follows the app rule, global setting or remembered choice, in that order. If TypePilot remembers English for Chrome, web pages may stay in English too. With none of these, TypePilot restores the previous mode when you return to the page in the same window. To turn off both rules, choose the first option in each row’s menu. Both rows will follow the app rule.

Chrome support is experimental. TypePilot uses Windows UI Automation to identify the focused control while Chrome is in front. We tested Microsoft Pinyin and the US keyboard on Windows 11 24H2. Other input methods remain unverified.

### Updates

Select **Settings** (the gear in the sidebar). The version row shows your installed version and the Windows community preview channel. Click **Check for updates** on the right to check now. TypePilot verifies the signature and installer checksum, then asks before installing.

The **second switch** controls automatic updates. It is off by default. Once you confirm, TypePilot checks on background starts such as sign-in and when your PC wakes, at most once every 24 hours. Opening the panel does not start a check.

Verified updates install automatically and restart TypePilot with your settings intact. Installation is skipped while the panel is open. You can always check manually. Both update controls are also available from the tray icon’s context menu.

## macOS

Before installing, expand **Checksum verification and self-signed install notes** above to verify the SHA-256 checksum and review the self-signed install steps. Quit any running preview, drag TypePilot to Applications, eject the disk image and open the installed app.

Chrome address bar and web page rules are optional and experimental. Assigning either requires Accessibility access for the main app. You can check the permission status and open System Settings from **Settings** (the gear in the sidebar), or check the status in the menu bar. Without access, TypePilot uses the app rule. If it cannot identify the region after access is granted, it leaves the current source unchanged. Choose the first option in both Chrome menus to follow the app rule and stop inspecting Chrome controls.

Switching pauses during secure input. Pinyin switching relies on private macOS interfaces. If the request cannot be sent, a temporary window may briefly take focus. Consider ignoring launcher apps.

### Sign-in startup and updates

Select **Settings** (the gear in the sidebar) to toggle launch at sign-in (runs in the background without opening the window), check Accessibility permission status, and manage updates.

Community builds use [Sparkle](https://github.com/sparkle-project/Sparkle) with [GitHub Releases](https://github.com/Adonis0123/typepilot/releases). By default, the menu bar app checks daily, downloads in the background and installs on quit. Closing settings alone leaves the app running.

- Manage updates from either **Settings** or the menu bar. **Settings** shows your installed version, last check time, a button to check now, and separate switches for daily checks and automatic downloads. In the menu bar, the group just above the quit command keeps the same check item and submenu.
- Automatic downloads can be turned off independently. Disabling scheduled checks also turns off downloads. Re-enabling checks leaves downloads off until you select them again.
- Move the app out of the disk image into Applications before launching. TypePilot verifies both the feed and update archive. A rejected update leaves the existing version installed.

Ad-hoc previews have no update subscription.

## App rules and statistics

![TypePilot on macOS showing separate Chrome address bar and web page rules](docs/images/typepilot.png)

The screenshot uses sample data. Open `TypePilot.app` to see settings on first launch.

1. On Windows, click the TypePilot tray icon. On macOS, open the TypePilot menu in the menu bar and choose the item with the `⌘,` shortcut.
2. Select the **grid icon** in the sidebar to open app rules. Use the menu next to an app to choose its input source. Microsoft Pinyin on Windows offers separate Chinese and English modes. Changes are saved immediately.
3. Switch away and back, then type the first character. You can still switch manually while using the app.

Click **+** at the top right to search by app name or, on Windows, by executable name such as `notepad.exe`. You can also choose an app from disk. Cancelling leaves the rules unchanged.

Use the toggle at the bottom of the sidebar to pause or resume automatic switching. Closing settings leaves TypePilot running in the background. To quit, open the TypePilot menu in the system tray or menu bar and choose the last item.

By default, TypePilot leaves an unfamiliar app alone. If you change the input source manually, TypePilot remembers your choice when you leave the app. If the system removes that source, choose a new one manually.

You can set a fixed global source and override it per app. In an app’s menu, the first option restores the global setting. The last option tells TypePilot to ignore that app.

Select the **bar chart** in the sidebar to see the seven-day trend, today’s totals and all-time totals. Switching back to the original source within five seconds counts as a correction. Estimated time saved is confirmed switches minus corrections, multiplied by the adjustable cost per switch (default 1.6 seconds). A system-reported switch does not prove that the first character was correct. TypePilot does not read what you type.

## Source and build

Both platforms share [rules, storage and switching decisions](crates/pilot/). The resident process runs independently of the settings window. The Rust toolchain is pinned in [rust-toolchain.toml](rust-toolchain.toml).

### Windows

[Resident](platforms/windows/core/) · [Chrome detection](platforms/windows/core/src/chrome.rs) · [Settings](platforms/windows/panel/) · [Installer and updates](platforms/windows/installer/) · [Windows 0.3.0 source](https://github.com/Adonis0123/typepilot/tree/windows-v0.3.0/platforms/windows)

Use Linux, WSL2 or macOS with rustup, Zig and Python 3. Run these commands from the repository root.

```sh
rustup target add x86_64-pc-windows-gnu
platforms/windows/build-windows.sh all
```

The script checks formatting, runs tests and Clippy, and creates an unsigned installer at `platforms/windows/build/releases/TypePilot-win-Setup.exe` with a SHA-256 file. WSL2 also runs the Windows test executables. Other hosts only cross-compile them. To install this local build for the current Windows account from WSL2, run `platforms/windows/install-local.sh --skip-build`.

Local builds are unsigned by default. For a community release, use Python 3.11+, OpenSSL and osslsigncode with `platforms/windows/build-windows.sh release`. Set `TYPEPILOT_SIGN_DIR` to a private directory outside the repository. See [Windows release](docs/release.md#windows-%E5%8F%91%E5%B8%83) for key requirements.

The optional local install script checks the package before and after copying it to Downloads, preserves existing downloads and starts the resident in the background. For silent setup, use `--silent`. Optional flags include `--background`, `--no-launch`, `--desktop-shortcut` / `--no-desktop-shortcut` and `--autostart` / `--no-autostart`. Use `--uninstall` to remove the app. Add `--remove-data` only when you want to delete saved rules and statistics.

### macOS

Use an Apple Silicon Mac with Command Line Tools and rustup. The Rust core uses native system APIs. An independent settings process uses [Native Shell](https://github.com/longbridge/nsh) 0.9.0.

```sh
scripts/verify.sh
scripts/package.sh
```

The local build creates `target/TypePilot.app` and `target/TypePilot-macOS.zip`. By default the ad-hoc bundle IDs end in `.adhoc`. Set `TYPEPILOT_SIGN_IDENTITY` for a fixed local signing identity. Both local builds omit Sparkle. See [community release checks](docs/release.md#%E7%A4%BE%E5%8C%BA%E7%89%88%E5%8F%91%E5%B8%83%E5%89%8D%E6%A3%80%E6%9F%A5) for the distribution build.

The offline checks use synthetic transports and control hierarchies. They never send keys to another app. See the [release and acceptance guide](docs/release.md) for real typing, Chrome and Windows probes. The optional `scripts/agy` launcher selects Gemini 4 Carbon High for one development session. Switching works offline without AI. Update requests contact GitHub.

## Local data

Rules and counters live in `Application Support/TypePilot/` under the user's Library on macOS, and in `%LOCALAPPDATA%\TypePilot\` on Windows. The settings and tray processes share `rules.json`. Only the resident process writes `state.json`. Both must be regular files. Invalid rules pause switching. An invalid state file pauses statistics writes until repaired.

macOS uses app defaults. Windows keeps the update preference, check time, verification record and downloaded installer in the `updates` subdirectory of its data folder. Update checks never send switching history, rules, window titles, URLs or typed content. The app stores per-app input choices and daily counters. It does not store window titles, URLs or typed content.

## Design and credits

- [Release and acceptance guide](docs/release.md)
- TypePilot uses [GPL-3.0-only](LICENSE). Foreground switching incorporates [MacIMEKitC](https://github.com/harukawu/MacIMEKit) under its [MIT license](platforms/macos/vendor/MacIMEKitC/LICENSE). See [local modifications](platforms/macos/vendor/MacIMEKitC/README.md).
- Community builds include the [Sparkle](https://github.com/sparkle-project/Sparkle) license. See also the [Rust dependency notices](platforms/macos/Resources/ThirdPartyNotices.txt).
- [Windows third-party notices](platforms/windows/assets/ThirdPartyNotices.txt)
