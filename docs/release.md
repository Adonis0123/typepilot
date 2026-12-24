# 发布与验收

完整的历史验收记录和 Windows 实现快照见提交 `8238766` 的 `docs/acceptance.md` 与 `docs/architecture/2026-12-17-windows.md`。

## 已验证的结果与限制

2026-12-15 至 16 日，macOS 27.2.1，Apple 芯片。两个应用交替切换时，签名候选版在预设 60 ms 和 85 ms 后打字的 58 次输入全部正确。缩短到 25 ms 后，30 次中有 2 次应输入英文却打出了汉字。专用窗口等待回执后打字，连续 200 次得到预期汉字。完整的应用切换延迟仍待验证。没有竞品同机对照数据，不能认定快 100 倍。

| 实验 | 已观察 | 仍需验证 |
| --- | --- | --- |
| 0 · macOS 切换 | 一轮主路径 200 次均得到汉字，切换调用 p95 为 15.09 ms。临时窗口回退 20 次均得到汉字，调用 p95 为 96.68 ms。模拟焦点在发送前改变时未发送，在发送后改变时拒绝结果。 | 从应用焦点变化到生效的 p95 ≤ 20 ms、回退 ≤ 150 ms 和系统设置组合仍为 UNVERIFIED。 |
| 2 · Windows 11 | 在 Windows 11 24H2（Build 26100.4349）跑通探测器预检、`crates/pilot` 原生 NTFS 单测、五类宿主各 50 轮微软拼音输入模式切换（回读 0 失败，调用 p95 0.104–0.496 ms）与非前台缓存句柄离开回读（0.05–0.15 ms）。定位新版记事本 `RichEditD2DPT` 独立线程穿透约束。 | 实测期间桌面处于系统锁屏态，解锁后物理 `SendInput` 真实首字防假切换检验与多键盘布局输入源切换仍为 UNVERIFIED。 |
| 1 · Chrome | 默认不监听区域，macOS 不设 AXEnhancedUserInterface；Windows 11 Chrome 158 默认未展开网页 DOM 无障碍树时，原生 Views UIA 树已直接暴露地址栏控件。 | 仍需验证真实前台实打、发行版授权及更多网页。分区继续默认关闭。 |
| 3 · 空闲开销 | macOS 空托盘占 15 MB，锁屏下两轮占 15–16 MB，间隔 5 秒的 4 次 CPU 采样均为 0.0%。Windows 11 24H2 常驻核心 `typepilot.exe`（1.45 MiB）空闲专用工作集仅 1.38 MiB（1.45 MB），总工作集 13.03 MiB。 | 两端正常桌面长期空闲与高频切换负载仍为 UNVERIFIED。 |
| 4 · 面板启动 | macOS 空窗口首次创建 Native Shell 766 ms、Slint 838 ms，后续 138–165 ms。Windows 11 4K（200% DPI）真机首帧：Native Shell 0.9.0 冷启动 335.65 ms、热启动中位数 218.9 ms、专用工作集 18.8–19.0 MiB，排版无缺字且带原生窗口按钮，已选定 Native Shell。 | macOS 菜单栏真实冷启动首帧仍为 UNVERIFIED。 |

## 前台实验复测方法

使用专用空窗口，关闭其他会主动切换输入法的工具。不要在密码框或有未完成输入时运行。完成后检查原输入源。测试中途切到其他应用时，探测器会停止，避免向用户窗口发送测试内容。

1. 运行 `scripts/verify.sh`。在系统的「自动切换到文稿的输入法」关闭和开启状态各测一次，结束后恢复原设置。
2. 先运行 `platforms/macos/spikes/mac.sh a 3` 和 `platforms/macos/spikes/mac.sh c 3`，确认 ABC 和拼音两组对照通过。再分别运行 `platforms/macos/spikes/mac.sh d 20`、`platforms/macos/spikes/mac.sh p 200`、`platforms/macos/spikes/mac.sh w 20`，依次检查后台直接选择、前台 TSM 和临时窗口。探测器只向自己的 NSTextView 发送固定键码，检查提交的首字。`call_p95` 只覆盖切换调用。`request_to_commit_p95` 从发出请求算到前台提交正确汉字，包含候选转换。
3. 另用两个真实应用验证固定规则、自动记忆、连续切换、系统移除输入源和安全输入。分别记录焦点变化到第一个正确字符的耗时、未生效次数和丢键次数。
4. 打开 Chrome，先把焦点放在网页输入框，再运行 `target/chrome-probe`。有多个 Chrome 主进程时，用 `target/chrome-probe <pid>` 指定测试实例。`initial` 记录首次读取。看到 `ready` 后，从地址栏开始，和网页输入框交替 100 次，最长 180 秒。逐次对照操作、区域和查询耗时，额外比较关闭与开启分区时的 CPU。未识别的通知单列为 `unknown`，不会改变上次确认的区域。有任一条未知记录时探测器返回失败。程序输出不包含网址或文字。

## Windows 实验

```sh
zig cc -target x86_64-windows-gnu -O2 -s -Wall -Wextra -Werror \
    platforms/windows/spikes/windows.c \
    -limm32 -luser32 -lole32 -loleaut32 -ladvapi32 -luuid \
    -o target/TypePilot-Windows-Probe.exe
```

探测器提供三种运行模式（`--help` 查看参数说明，不建窗口、不注热键）：

1. `--inspect`：后台只读预检，不创建窗口、不改变焦点或当前状态。依次读取系统键盘布局列表、每窗口开关（`UserPreferencesMask` 与 `SPI_GETTHREADLOCALINPUTSETTINGS`）、TSF 启用项与键盘类别标记（`GUID_TFCAT_TIP_KEYBOARD`），以及当前前台窗口类名、UWP 解包结果和 `WM_IME_CONTROL` 只读状态。
2. `--self-test [rounds]`：创建专用前台窗口（2 至 500 轮，默认 50 轮），交替设置微软拼音输入模式并向自身编辑框发送 `N`、`I` 和空格，核对回读状态与实际提交的首字以统计假切换。一旦焦点移出测试窗口或检测到修饰键按下，立即输出 `aborted_focus_lost=1` 并中止，不把失焦计入假切换，也不修改其他窗口状态。
3. 无参数（或 `--interactive`）：多宿主热键实验。先选择微软拼音（另装美式英语布局可同时测输入源切换）。在普通 Win32、Windows Terminal、UWP、新版记事本、Electron 五类空白测试窗口中分别按一次 `Ctrl+Alt+F8`，每次测试 50 轮，完成后再换窗口；最后切到另一窗口按 `Ctrl+Alt+F9` 检查上一个窗口离开后的回读并退出。核对 `source_tested`、`source_fail`、`mode_fail`、`restored`、`departed_readable` 与 `departed_match`。未安装第二个布局时不能把跳过的输入源实验计为通过；遇到 `restored=0` 先检查原输入模式，回读结果仍须以实际打字为准。

## 社区版发布前检查

适用于 Apple 芯片、macOS 14 及以上。当前验证环境为 macOS 27.2.1。发布脚本使用 [macos-app-kit](https://github.com/Adonis0123/macos-app-kit) 的社区发行流程。默认带 [Sparkle 2.10.0](https://github.com/sparkle-project/Sparkle/releases/tag/2.10.0)，自签发行包未经 Apple 公证。

1. 准备两个独立身份。应用用长期自签证书，更新用 Ed25519。只在仓库外保存签名材料并离线备份。导入应用证书由本人完成。首次发行后不要随意改变应用标识、证书、公钥或更新地址。
2. 将 `MACOS_APP_KIT` 指向受信任的工具仓库（使用 `--publish` 一键发布时，须使用支持 `publish-community` 子命令的 `macos-app-kit` 版本）。将 `TYPEPILOT_SIGNING_DIR` 指向仅限本人访问的目录，包含 `typepilot.crt`、`sparkle-public.txt` 和 `sparkle-private.key`。后两项分别是 32 字节 Ed25519 公钥和种子的 Base64 表示。签名流程通过标准输入传入种子。
3. 运行 `scripts/prepare-release.sh`。脚本会先校验工作树干净并运行 `scripts/verify.sh`，再执行 `diagnose --strict`，用 Cargo 版本号构建 Apple 芯片版本，核对主程序与面板的版本、更新开关和库验证例外，然后打包、验签并检查 GitHub 历史记录。无参运行只输出到本地 `build/`，不会提交、推送、打标签或发布。
4. 发布前核对 `build/` 中的 DMG、版本 ZIP、`appcast.xml`、校验值和双语说明。确认待发布源码和安装包来自同一份代码。公开升级地址固定为 `https://github.com/Adonis0123/typepilot/releases/latest/download/appcast.xml`。

### macOS 社区版打包与一键发布

仅本地打包（不打标签、不上传、不发布）：

```sh
scripts/prepare-release.sh
```

单命令打包并发布社区版（需要支持 `publish-community` 的 `macos-app-kit` 版本）：

```sh
scripts/prepare-release.sh --publish /tmp/whats-new.md --title "简短标题"
```

- `--publish` 指定的更新说明文件须为非空 Markdown，且物理路径位于仓库之外（例如 `/tmp/whats-new.md`），脚本会拒绝仓库内的文件以防触发或绕过干净工作树检查。
- 传 `--publish` 且未传 `--dry-run` 时，脚本在编译前先向规范仓库 `Adonis0123/typepilot` 校验默认分支 `HEAD` 与本地提交一致、目标标签 `vX.Y.Z` 尚未存在且尚无同名发布或草稿；打包后再次确认 `HEAD` 与工作树未变动，再调用 `macos-release.py publish-community` 合并说明、以草稿上传全部资产、核对 GitHub 返回的 SHA-256 摘要，全部一致后再切为公开和 `latest`。
- 可附加 `--dry-run` 执行本地构建、打包与只读 GitHub 连续性检查，并打印发布计划，但不创建、上传或公开任何发布（也不打标签）；末尾可追加额外附件路径（如独立校验文件或补丁）。
- 本机跑通 `scripts/verify.sh` 与打包校验后可直接发布，不必等待 GitHub Actions macOS 托管构建机排队；若后续发现真实缺陷，再发更高版本号修复。

`scripts/prepare-macos.py` 只接受与上游 Swift 包描述中 SHA-256 一致的 Sparkle 压缩包。更新 Rust 依赖后，重新用 cargo-about 0.9.3 按 Apple Silicon 工作区生成依赖清单，排除测试与构建依赖。校对缺少原文的上游项目后更新 `platforms/macos/Resources/ThirdPartyNotices.txt`。

本地演练无法证明真实发布地址已提供有效清单，也无法验证干净 Mac 首次放行、旧授权跨正式升级保留或不同 macOS 版本的行为。需要在发布后用实际清单和正式包复核。

## Windows 发布

1. 单独签名常驻核心和设置面板。压缩并装入安装器后，再签名安装器。三个程序用同一个 Authenticode 自签证书和 RFC 3161 时间戳。Windows 默认不信任该证书，安装器不会写入证书存储。
2. 用另一把 Ed25519 密钥签名 `TypePilot-win-Update.json` 中的原始 `signed` 字符串。更新器内置公钥。清单指定产品、平台、渠道、严格的三段版本、文件名、长度、摘要、签发时间与失效时间。有效期最多 180 天。密钥轮换需要先发布可识别新公钥的过渡版本。

发布使用 `platforms/windows/build-windows.sh release`。`TYPEPILOT_SIGN_DIR` 指向仓库之外的私有目录。`signing.crt` 和 `signing.key` 用于代码签名，`updates.key` 必须匹配 `installer/src/update/public-key.txt` 的 Ed25519 公钥。私钥仅限所有者访问。应单独安全备份，不能放在源码、发布附件或安装目录里。

Windows 标签独立于 macOS。预览版的三个附件是 `TypePilot-win-Setup.exe`、`TypePilot-win-Setup.exe.sha256` 和 `TypePilot-win-Update.json`。只需要下载第一个文件即可安装。发布时保持预览状态，避免改变 macOS 的默认更新地址。
