# TypePilot

[English](README.md) · **简体中文**

按应用记住输入源。比如终端使用 ABC，切回编辑器时恢复简体拼音。

**[下载 TypePilot.dmg](https://github.com/Adonis0123/typepilot/releases/latest/download/TypePilot.dmg)** · Apple 芯片 · macOS 14 及以上 · [更新说明与 SHA-256 校验值](https://github.com/Adonis0123/typepilot/releases/latest)

![TypePilot 的应用规则窗口，显示 Chrome 地址栏和网页的独立设置](docs/images/typepilot.png)

截图使用演示数据。首次运行时没有预设规则。界面为简体中文。Windows 版仍在实验中。

## 安装

社区版使用自签证书，未经 Apple 公证。请先核对发布页的 SHA-256 校验值。若在使用预览版，先从菜单栏退出。打开安装包，将 TypePilot 拖进「应用程序」，推出磁盘映像后再启动。

若 macOS 提示无法验证开发者，请先阅读 [Apple 的说明](https://support.apple.com/zh-cn/102445)。确认来源可信后，可在「系统设置 → 隐私与安全性」中对 TypePilot 选择「仍要打开」。若校验值不符、文件损坏或系统报告恶意软件，请停止安装。

## 使用

1. 打开 `TypePilot.app`。首次启动会打开面板，以后点菜单栏的键盘图标。
2. 在「应用规则」中点应用右侧的输入源。勾号表示当前选择。用方向键浏览，按回车确认，按 Esc 取消。选定后自动保存。
3. 切到别的应用再回来，检查第一个字。停留期间可以手动改，TypePilot 不会强行切回。

列表里找不到应用时，点右上角「添加应用」。可以按名称搜索运行中的应用，或点「选择其他应用」从磁盘选择。随后选定输入源。取消选择不会新增规则。

左下角的「自动切换」可随时暂停或恢复。关闭面板后菜单栏核心继续运行。要完全退出，请用菜单栏的「退出 TypePilot」。

默认使用自动记忆。第一次进入应用保持不动，离开时记住手动改过的输入源。系统移除该输入源后，原记忆会标为「已移除」。在这个应用手动换一次，离开时就会更新记忆。

选择全局指定输入源后，没有单独规则的应用都用它。把应用改回「跟随全局」即可取消应用级指定。选「忽略此应用」可暂停对该应用的处理。

Chrome 的地址栏和网页是可选的实验功能。把区域改回「跟随应用」可单独取消。两个区域都取消后，TypePilot 不再查询 Chrome 控件。首次启用需要为主应用授予辅助功能权限，授权状态见菜单栏。未授权时按应用处理。已授权但无法确认区域时保持当前输入源。

系统开启安全输入时暂停处理。拼音切换依赖 macOS 未公开的接口。无法发出请求时，普通应用可能短暂失焦。临时窗口每次进入应用最多尝试一次。启动器等浮层应用建议设为忽略。

侧栏显示今天的切换次数。打开「切换统计」可看近 7 天的趋势。右上角的「今天」和「累计」切换下方的汇总范围。

5 秒内手动改回原输入源算一次纠正。估算节省时间按（系统确认的切换次数 − 纠正次数）× 每次耗时计算。默认 1.6 秒，可在统计页调整。程序不读取实际键入的字，因此系统确认的切换数仍可能包含假切换。

## 软件更新

社区发行版用 [Sparkle](https://github.com/sparkle-project/Sparkle) 从 [GitHub Releases](https://github.com/Adonis0123/typepilot/releases) 获取更新。默认每天检查一次，后台下载，在退出 TypePilot 时安装。只关闭设置窗口不会退出主程序。

- 点菜单栏的键盘图标，选择「检查更新…」可立即检查。「自动更新」里能看到版本和上次检查时间。
- 可以只关闭自动下载。关闭每天检查会同时关闭下载。重新开启检查后，下载仍保持关闭，直到你主动勾选。
- 从只读磁盘映像打开时，先将 TypePilot 拖进「应用程序」再启动。程序会验证更新清单和下载包。验证失败时保留当前版本。

临时签名预览包不订阅更新。社区版使用独立的自签证书，未经 Apple 公证。首次安装时请核对安装包来源和发布页提供的 SHA-256。

## 构建和检查

需要 Apple 芯片 Mac、系统命令行开发工具和 rustup。项目工具链由 `rust-toolchain.toml` 固定。常驻核心用 Rust 与 macOS 系统接口。独立窗口使用 [Native Shell](https://github.com/longbridge/nsh) 0.9.0。

```sh
scripts/verify.sh
scripts/package.sh
```

构建结果为 `target/TypePilot.app` 和 `target/TypePilot-macOS.zip`。本地构建默认使用临时签名，应用标识带 `.adhoc`。也可以通过 `TYPEPILOT_SIGN_IDENTITY` 指定固定本地签名身份。两种构建都不包含更新组件。社区版请参阅[发布前检查](docs/acceptance.md#社区版发布前检查)。

默认检查用模拟传输和控件数据验证焦点保护与区域识别，不会向前台发键。真实键入、Chrome 和 Windows 的实验步骤见[验收记录](docs/acceptance.md)。

开发时可用 `scripts/agy` 启动当前项目的 Gemini 4 Carbon High。它只为本次命令选择模型。输入源切换不依赖 AI 或网络。更新检查和下载会访问 GitHub。

## 本机数据

规则和统计位于用户资源库的 `Application Support/TypePilot/`。面板与菜单栏共同修改 `rules.json`，只有常驻核心写入 `state.json`。两者都须为普通文件。规则损坏会暂停切换，统计文件损坏会暂停保存。修复后自动恢复。

状态包含按应用记住的输入目标和按天、应用汇总的计数。不会保存窗口标题、网址或输入内容。退出菜单栏应用后停止自动切换。

更新偏好保存在系统的应用偏好设置中。更新检查不会发送规则、切换记录、窗口标题、网址或输入内容。

## 设计与来源

- [术语](GLOSSARY.md) · [方案](docs/spec.md) · [架构](docs/architecture/2026-12-15-macos.md) · [自动更新](docs/architecture/2026-12-16-updates.md) · [决策](docs/adr/)
- [如何判断切换生效](docs/research/2026-12-15-acceptance-design.md) · [原始调研](docs/research/2026-12-15-findings.md)
- 项目采用 [GPL-3.0](LICENSE)。前台切换使用 [MacIMEKitC](https://github.com/harukawu/MacIMEKit)，保留 [MIT 许可](vendor/MacIMEKitC/LICENSE)和[修改说明](vendor/MacIMEKitC/README.md)。
- [Sparkle](https://github.com/sparkle-project/Sparkle) 的许可文件随发行版提供。Rust 依赖的署名见[第三方声明](Resources/ThirdPartyNotices.txt)。
