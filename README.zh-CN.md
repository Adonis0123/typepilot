# TypePilot

[English](README.md) · **简体中文**

**按应用自动切换输入法，支持 Windows 11 与 macOS。无需浏览器扩展，就能让 Chrome 地址栏用英文、网页用中文。**

![在 Chrome 地址栏打英文，再到网页输入框打中文，TypePilot 自动切换输入源](docs/images/demo.gif)

macOS 真实录屏。地址栏指定 ABC，网页使用拼音，全程没有按输入法切换键。

- **双端原生，Rust 编写**：常驻核心不带界面框架，Windows 空闲仅占约 1.4 MB 内存，macOS 约 15 MB，零轮询，空闲 CPU 0%。设置面板独立运行，关窗即释放内存。
- **Chrome 地址栏与网页分区**：按需通过系统无障碍接口识别，不装浏览器扩展，也不开启 Chrome 完整网页无障碍树。
- **专治假切换与状态回弹**：针对 macOS 切拼音假切换和 Windows 微软拼音切英文回弹做了底层处理，均做过首字实打验证。
- **开箱自动记忆，尊重手动切换**：未配置的应用自动记住你离开前的选择；停留在应用里手动切换时不会跟你抢。
- **完全离线，纯本地，GPL-3.0 开源**：规则与统计只保存在本机 JSON，不记录窗口标题、网址或输入内容。

## 下载

| 系统 | 下载 | 版本说明与校验 | 源码 |
| --- | --- | --- | --- |
| Windows 11 x64 | [TypePilot-win-Setup.exe](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.3.0/TypePilot-win-Setup.exe)（16.2 MB） | [0.3.0 社区预览版](https://github.com/Adonis0123/typepilot/releases/tag/windows-v0.3.0) · [SHA-256](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.3.0/TypePilot-win-Setup.exe.sha256) | [Windows 源码](platforms/windows/) |
| macOS 14 及以上，Apple 芯片 | [TypePilot.dmg](https://github.com/Adonis0123/typepilot/releases/latest/download/TypePilot.dmg)（10.0 MB） | [macOS 最新版](https://github.com/Adonis0123/typepilot/releases/latest) | [常驻程序](platforms/macos/core/) · [设置面板](platforms/macos/panel/) |

> 界面目前为简体中文，首次安装没有预设规则。切换输入法无需联网，也不用装浏览器扩展。社区发行版使用自签证书，安装前请核对 SHA-256。

<details>
<summary>安装校验与自签证书放行说明（Windows SmartScreen / macOS Gatekeeper）</summary>

#### Windows 校验与放行

下载[安装包](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.3.0/TypePilot-win-Setup.exe)和 [SHA-256 校验文件](https://github.com/Adonis0123/typepilot/releases/download/windows-v0.3.0/TypePilot-win-Setup.exe.sha256)。在下载目录打开 PowerShell，运行以下命令：

```powershell
Get-FileHash .\TypePilot-win-Setup.exe
```

核对时忽略字母大小写。若校验值不一致，请停止安装。预览版使用自签证书，Windows 的 SmartScreen 可能提示风险，无需安装根证书。

#### macOS 校验与放行

社区版使用自签证书，未经 Apple 公证。安装包（`TypePilot.dmg`）本身不签名，仅对 `TypePilot.app` 自签；在 macOS 15 及以上版本，通常只需在首次启动应用时手动放行一次。视系统版本而定，安装包也可能被拦截。

请用 **Safari 或 Chrome** 从[发布页](https://github.com/Adonis0123/typepilot/releases/latest)直接下载 `TypePilot.dmg`。不要在 Mac App Store 版飞书、微信等沙盒聊天应用内保存安装包：沙盒若给文件加上 `0x0004` 隔离标记，即使点了「仍要打开」仍可能报 `-10810` 或 `Operation not permitted`。遇到这种情况，请改用浏览器重新下载。

打开前，在终端运行以下命令，并与[发布页](https://github.com/Adonis0123/typepilot/releases/latest) `SHA256SUMS.txt` 中该安装包的 SHA-256 逐位比对（DMG 内附 `Help 安装帮助.html` 可查看离线帮助）：

```sh
shasum -a 256 "$HOME/Downloads/TypePilot.dmg"
```

若校验值不符、系统提示文件已损坏或含恶意软件，**请停止安装并删除文件**。

1. 打开 `TypePilot.dmg`，将 `TypePilot.app` 拖进「应用程序」，再推出磁盘映像。
2. 从「应用程序」启动 `TypePilot.app`。系统提示「无法验证」时，先点「完成」。确认来源可信且校验值一致后，打开「系统设置 → 隐私与安全性」，向下滚动到「安全性」，点 **TypePilot** 旁的「仍要打开」并确认。若系统连安装包也拦截，用同样的方法放行。参考 [Apple 官方说明](https://support.apple.com/zh-cn/102445)。

</details>

## Windows

### 安装与登录自启

安装前请展开上方「安装校验与自签证书放行说明」核对 SHA-256。

1. 双击 `TypePilot-win-Setup.exe`。
2. 如需登录自启，勾选中间的「登录 Windows 时自动在后台启动」。首次安装默认关闭。第一项控制桌面快捷方式，第三项控制安装后是否打开设置。
3. 点底部两个按钮中靠左的「立即安装」。程序只为当前用户安装，无需管理员权限。

安装目录为 `%LOCALAPPDATA%\Programs\TypePilot`。以后可以从开始菜单打开 TypePilot，在左侧「设置」里切换「开机自启」。如果 Windows 已禁用启动项，点这一行的「打开启动设置」，在系统的「启动应用」里开启 TypePilot。

再次运行安装包可以更新或修复。已有规则、统计、桌面快捷方式和登录启动选择都会保留。可在「已安装的应用」中卸载。卸载时可另选清除数据。

### 试一下 Chrome 地址栏和网页

1. 打开 TypePilot，点侧栏的网格图标进入「应用规则」。找不到 Google Chrome 时，点右上角的「＋ 添加应用」，搜索 `chrome.exe`。
2. 在 Chrome 下方找到带放大镜图标的「地址栏」，点旁边的「用英文」。
3. 再到带地球图标的「网页」一行，点新出现的「用中文」。

如果没有快捷按钮，点该行右侧的输入源菜单。微软拼音的两个选项中，「中文」在前，「英文」在后。地址栏选「英文」，网页选「中文」。

**试打一次。** 在 Chrome 按 `Ctrl+L`，输入 `ni` 和空格。地址栏应保留英文字母。不按回车，直接点网页里的空白输入框，重复试打，应能输入中文。

只设置地址栏时，网页依次沿用应用规则、全局设置或自动记忆。如果之前记住了英文，网页也可能保持英文。三者都没有时，回到同一窗口的网页会恢复进入地址栏前的模式。在两行的菜单中都选第一项「跟随应用」，即可关闭分区规则。

Chrome 分区属于实验功能。Chrome 位于前台时，TypePilot 通过 Windows 的 UI Automation 接口识别当前控件。已在 Windows 11 24H2 上测试微软拼音和美式键盘，其他输入法尚未验证。

### 更新

点左侧「设置」，就能看到当前版本和 Windows 社区预览版标记。点版本右侧的「检查更新」可立即检查。TypePilot 会验证更新签名和安装包校验值，等你确认后再安装。

「自动更新」默认关闭。确认开启后，TypePilot 会在登录等后台启动时或电脑唤醒时检查更新，每 24 小时最多一次。打开设置面板不会触发检查。

新版通过验证后会自动安装并重启 TypePilot，保留已有设置。设置面板开着时会跳过本次自动安装。你随时可以手动检查。右键点托盘图标也能找到这两个更新选项。

## macOS

安装前请展开上方「安装校验与自签证书放行说明」核对 SHA-256 与自签放行步骤。若在使用预览版，先从菜单栏退出。打开安装包，将 TypePilot 拖进「应用程序」，推出磁盘映像后再启动。

Chrome 的地址栏和网页是可选的实验功能。把区域改回「跟随应用」可单独取消。两个区域都选第一项「跟随应用」后，TypePilot 不再查询 Chrome 控件。首次启用需要为主应用授予辅助功能权限，授权状态可在左侧「设置」或菜单栏查看，并在「设置」里一键打开系统设置。未授权时按应用处理。已授权但无法确认区域时保持当前输入源。

系统开启安全输入时暂停处理。拼音切换依赖 macOS 未公开的接口。无法发出请求时，普通应用可能短暂失焦。临时窗口每次进入应用最多尝试一次。启动器等浮层应用建议设为忽略。

### 开机自启与更新

点左侧「设置」，可以切换「开机自启」（登录后在后台运行，不打开设置窗口）、查看辅助功能权限状态，以及管理版本和自动更新。

社区发行版用 [Sparkle](https://github.com/sparkle-project/Sparkle) 从 [GitHub Releases](https://github.com/Adonis0123/typepilot/releases) 获取更新。默认每天检查一次，后台下载，在退出 TypePilot 时安装。只关闭设置窗口不会退出主程序。

- 在「设置」页或菜单栏均可操作更新：打开「设置」可查看当前版本、上次检查时间，点「检查更新」立即检查，或分别开关「每天检查更新」和「自动下载，退出时安装」。菜单栏「退出 TypePilot」上方同样保留「检查更新…」和「自动更新」子菜单。
- 可以只关闭自动下载。关闭每天检查会同时关闭下载。重新开启检查后，下载仍保持关闭，直到你主动勾选。
- 从只读磁盘映像打开时，先将 TypePilot 拖进「应用程序」再启动。程序会验证更新清单和下载包。验证失败时保留当前版本。

临时签名预览包不订阅更新。

## 应用规则与统计

![macOS 上的 TypePilot 应用规则，可为 Chrome 地址栏和网页分别设置输入源](docs/images/typepilot.png)

截图使用演示数据。首次打开 `TypePilot.app` 时会显示设置面板。

1. 在 Windows 上，单击托盘里的 TypePilot 图标。在 macOS 上，点菜单栏的键盘图标，选择标有 `⌘,` 的「打开 TypePilot…」。
2. 在「应用规则」中点应用右侧的输入源。Windows 上的微软拼音可选「中文」或「英文」。选定后自动保存。
3. 切到别的应用再回来，检查第一个字。使用时可以手动切换，TypePilot 不会强行切回。

点「添加应用」可按名称搜索。Windows 还支持搜索 `notepad.exe` 等文件名。找不到时，点「选择其他应用」从磁盘选择。取消选择不会新增规则。

用左下角的「自动切换」暂停或恢复切换。关闭面板后，TypePilot 仍在后台运行。要完全退出，请在托盘或菜单栏选择「退出 TypePilot」。

默认使用自动记忆。第一次进入应用保持不动，离开时记住手动改过的输入源。系统移除该输入源后，原记忆会标为「已移除」。在这个应用手动换一次，离开时就会更新记忆。

选择全局指定输入源后，没有单独规则的应用都用它。在应用菜单中选第一项「跟随全局」，即可取消应用级指定。选最后一项「忽略此应用」可暂停对该应用的处理。

侧栏显示今天的切换次数。点侧栏的柱状图图标打开「切换统计」，可看近 7 天的趋势。右上角的「今天」和「累计」切换下方的汇总范围。

5 秒内手动改回原输入源算一次纠正。估算节省时间按（系统确认的切换次数 − 纠正次数）× 每次耗时计算。默认 1.6 秒，可在统计页调整。程序不读取实际键入的字，因此系统确认的切换数仍可能包含假切换。

## 源码与构建

两个平台共用[规则、存储与切换逻辑](crates/pilot/)。常驻程序和设置面板各自独立运行。[rust-toolchain.toml](rust-toolchain.toml) 指定了 Rust 工具链版本。

### Windows

[常驻程序](platforms/windows/core/) · [Chrome 识别](platforms/windows/core/src/chrome.rs) · [设置面板](platforms/windows/panel/) · [安装与更新](platforms/windows/installer/) · [Windows 0.3.0 发布源码](https://github.com/Adonis0123/typepilot/tree/windows-v0.3.0/platforms/windows)

在 Linux、WSL2 或 macOS 上准备 rustup、Zig 和 Python 3。在仓库根目录运行以下命令。

```sh
rustup target add x86_64-pc-windows-gnu
platforms/windows/build-windows.sh all
```

脚本会检查格式，运行测试和 Clippy，生成未签名的安装包 `platforms/windows/build/releases/TypePilot-win-Setup.exe` 和 SHA-256 校验文件。WSL2 还会运行 Windows 原生测试，其他系统只编译这些测试。如需从 WSL2 为当前 Windows 账号安装这份本地构建，可运行 `platforms/windows/install-local.sh --skip-build`。

本地构建默认无签名。发布者可使用 Python 3.11 及以上、OpenSSL 和 osslsigncode 运行 `platforms/windows/build-windows.sh release`。`TYPEPILOT_SIGN_DIR` 指向仓库外的私有目录。签名材料和密钥要求见 [Windows 发布](docs/release.md#windows-发布)。

本地安装脚本在复制到「下载」目录前后各校验一次，保留已有下载文件，随后在后台启动常驻程序。静默安装用 `--silent`。可选 `--background`（后台启动）、`--no-launch`（暂不启动）、`--desktop-shortcut` / `--no-desktop-shortcut`（桌面快捷方式）及 `--autostart` / `--no-autostart`（登录启动）。卸载用 `--uninstall`。仅在确认清除规则与统计时加 `--remove-data`。

### macOS

需要 Apple 芯片 Mac、系统命令行开发工具和 rustup。常驻核心用 Rust 与 macOS 系统接口。独立窗口使用 [Native Shell](https://github.com/longbridge/nsh) 0.9.0。

```sh
scripts/verify.sh
scripts/package.sh
```

构建结果为 `target/TypePilot.app` 和 `target/TypePilot-macOS.zip`。本地构建默认使用临时签名，应用标识带 `.adhoc`。也可以通过 `TYPEPILOT_SIGN_IDENTITY` 指定固定本地签名身份。两种构建都不包含更新组件。社区版请参阅[发布前检查](docs/release.md#社区版发布前检查)。

默认检查用模拟传输和控件数据验证焦点保护与区域识别，不会向前台发键。真实键入、Chrome 和 Windows 的实验步骤见[发布与验收](docs/release.md)。

开发时可用 `scripts/agy` 启动当前项目的 Gemini 4 Carbon High。它只为本次命令选择模型。输入源切换不依赖 AI 或网络。更新检查和下载会访问 GitHub。

## 本机数据

Windows 把规则和统计保存在 `%LOCALAPPDATA%\TypePilot\`。macOS 则保存在用户资源库的 `Application Support/TypePilot/`。面板与托盘共同修改 `rules.json`，只有常驻核心写入 `state.json`。两者都须为普通文件。规则损坏会暂停切换，统计文件损坏会暂停保存。修复后自动恢复。

状态包含按应用记住的输入目标和按天、应用汇总的计数。不会保存窗口标题、网址或输入内容。退出 TypePilot 后停止自动切换。

macOS 使用系统的应用偏好设置。Windows 在数据目录的 `updates` 子目录保存自动更新开关、检查时间、验签记录和下载的安装包。更新检查不会发送规则、切换记录、窗口标题、网址或输入内容。

## 设计与来源

- [发布与验收](docs/release.md)
- 项目采用 [GPL-3.0-only](LICENSE)。前台切换使用 [MacIMEKitC](https://github.com/harukawu/MacIMEKit)，保留 [MIT 许可](platforms/macos/vendor/MacIMEKitC/LICENSE)和[修改说明](platforms/macos/vendor/MacIMEKitC/README.md)。
- [Sparkle](https://github.com/sparkle-project/Sparkle) 的许可文件随发行版提供。Rust 依赖的署名见[第三方声明](platforms/macos/Resources/ThirdPartyNotices.txt)。
- [Windows 第三方声明](platforms/windows/assets/ThirdPartyNotices.txt)
