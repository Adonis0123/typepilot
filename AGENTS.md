# AGENTS.md

TypePilot 按当前应用自动切换输入法，目标平台是 macOS 和 Windows。macOS 已发布 v0.1.0；Windows 已在独立工作区 `platforms/windows/` 落地常驻核心、设置面板与单文件安装器 `TypePilot-win-Setup.exe`，并在 Windows 11 24H2 完成真机实测。

先读 `GLOSSARY.md`（术语）、`docs/spec.md`（做什么、怎么做）、`docs/adr/`（不能擅自推翻的决定）和最新架构快照 `docs/architecture/2026-12-16-cross-platform.md`。

## 规则

- Windows 公开分发前须补齐代码签名、自动更新与多键盘布局输入源回归（真机实测与待验证边界见 `docs/acceptance.md`）。
- 常驻核心不依赖任何界面框架（ADR 0001）；共享规则、存储与面板视图模型留在 `crates/pilot`，双端常驻与面板外壳分开维护（ADR 0003）。
- 不轮询，只响应系统事件；跨进程调用都带超时。
- 假切换无法靠回读发现，验收要看实际打出的字。
- 不存、不上传窗口标题、网址和输入内容。
- 借用他人代码时保留来源和许可证声明（ADR 0002）。
- 文档不写本机绝对路径。
