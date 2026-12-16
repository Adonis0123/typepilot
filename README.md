# TypePilot

**English** · [简体中文](README.zh-CN.md)

TypePilot remembers the input source you use in each Mac app. Keep Terminal on ABC, for example, and switch back to Simplified Pinyin when you return to your editor.

**[Download TypePilot.dmg](https://github.com/Adonis0123/typepilot/releases/latest/download/TypePilot.dmg)** · Apple Silicon · macOS 14 or later · [Release notes and SHA-256](https://github.com/Adonis0123/typepilot/releases/latest)

![TypePilot rules with separate input sources for the Chrome address bar and web pages](docs/images/typepilot.png)

The screenshot uses sample data. A new installation starts without rules. The interface is in Simplified Chinese. Windows support is experimental.

## Install

The Community build is self-signed and has no Apple notarization. Verify the DMG against the SHA-256 on the release page. Quit any running preview, drag TypePilot to Applications, eject the disk image and open the installed app.

If macOS cannot verify the developer, review [Apple’s guidance](https://support.apple.com/en-us/102445) before allowing this app in **System Settings → Privacy & Security**. Stop if the checksum differs or macOS reports damage or malware.

## Getting started

1. Open `TypePilot.app`. The settings window appears on first launch. To return, click the keyboard icon in the menu bar and choose **打开 TypePilot…**.
2. Under **应用规则**, select an input source next to an app. Use the arrow keys and Return to select or Escape to cancel. Changes are saved immediately.
3. Switch away and back, then type the first character. You can still change the input source manually while using the app.

Choose **添加应用** to search running apps or select an app on disk. Cancelling leaves the rules unchanged. The sidebar switch pauses or resumes switching. Closing settings leaves the menu bar app active. Choose **退出 TypePilot** to quit.

Automatic memory leaves an unfamiliar app alone. When you change the input source manually and leave the app, TypePilot remembers that choice. If the system removes that source, choose a new one manually. You can also set a fixed global source, override it per app, select **跟随全局** to remove an override, or select **忽略此应用** to leave an app alone.

Chrome address bar and web page rules are optional and experimental. Assigning either requires Accessibility access for the main app. Without access, TypePilot uses the app rule. If it cannot identify the region after access is granted, it leaves the current source unchanged. Set both regions to **跟随应用** to stop inspecting Chrome controls.

Switching pauses during secure input. Pinyin switching relies on private macOS interfaces. If the request cannot be sent, a temporary window may briefly take focus. Consider ignoring launcher apps.

**切换统计** shows a seven-day trend, today's totals and all-time totals. Returning to the original source within five seconds counts as a correction. Estimated time saved is confirmed switches minus corrections, multiplied by the adjustable cost per switch (default 1.6 seconds). A system-reported switch does not prove that the first character was correct. TypePilot never inspects what you typed.

## Software updates

Community builds use [Sparkle](https://github.com/sparkle-project/Sparkle) with [GitHub Releases](https://github.com/Adonis0123/typepilot/releases). By default, the menu bar app checks daily, downloads in the background and installs on quit. Closing settings alone leaves the app running.

- Select **检查更新…** to check now. **自动更新** shows the installed version and last check time.
- Automatic downloads can be turned off independently. Disabling scheduled checks also turns off downloads. Re-enabling checks leaves downloads off until you select them again.
- Move the app out of the disk image into Applications before launching. TypePilot verifies both the feed and update archive. A rejected update leaves the existing version installed.

Ad-hoc previews have no update subscription. Community builds are self-signed and not notarized by Apple. Check the source and SHA-256 on the release page before installing.

## Build and verify

Use an Apple Silicon Mac with Command Line Tools and rustup. The toolchain is pinned in `rust-toolchain.toml`. A Rust core uses native system APIs. An independent settings process uses [Native Shell](https://github.com/longbridge/nsh) 0.9.0.

```sh
scripts/verify.sh
scripts/package.sh
```

The local build creates `target/TypePilot.app` and `target/TypePilot-macOS.zip`. By default the ad-hoc bundle IDs end in `.adhoc`. Set `TYPEPILOT_SIGN_IDENTITY` for a fixed local signing identity. Both local builds omit Sparkle. See [community release checks](docs/acceptance.md#社区版发布前检查) for the distribution build.

The offline checks use synthetic transports and control hierarchies. They never send keys to another app. See the [test record](docs/acceptance.md) for real typing, Chrome and Windows probes. The optional `scripts/agy` launcher selects Gemini 4 Carbon High for one development session. Switching works offline without AI. Update requests contact GitHub.

## Local data

Rules and counters live in `Application Support/TypePilot/` under the user's Library. The settings and menu bar processes share `rules.json`. Only the resident process writes `state.json`. Both must be regular files. Invalid rules pause switching. An invalid state file pauses statistics writes until repaired.

Update preferences use macOS app defaults. Update checks never send switching history, rules, window titles, URLs or typed content. The app stores per-app input choices and daily counters. It does not store window titles, URLs or typed content.

## Design and credits

- [Glossary](GLOSSARY.md) · [Specification](docs/spec.md) · [macOS architecture](docs/architecture/2026-12-15-macos.md) · [Updates](docs/architecture/2026-12-16-updates.md) · [Decisions](docs/adr/)
- [First-character verification](docs/research/2026-12-15-acceptance-design.md) · [Original research](docs/research/2026-12-15-findings.md)
- TypePilot uses [GPL-3.0-only](LICENSE). Foreground switching incorporates [MacIMEKitC](https://github.com/harukawu/MacIMEKit) under its [MIT license](vendor/MacIMEKitC/LICENSE). See [local modifications](vendor/MacIMEKitC/README.md).
- Community builds include the [Sparkle](https://github.com/sparkle-project/Sparkle) license. See also the [Rust dependency notices](Resources/ThirdPartyNotices.txt).
