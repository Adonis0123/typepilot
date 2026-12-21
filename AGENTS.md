# AGENTS.md

TypePilot 按当前应用自动切换输入法，支持 macOS 和 Windows。共享的规则引擎、存储和面板视图模型在 `crates/pilot`；两端的常驻程序和面板在 `platforms/macos/` 与 `platforms/windows/`（后者是独立 Cargo 工作区）。

- 改完跑 `scripts/verify.sh`。它先跑 `scripts/check-guardrails.py`，检查依赖边界、隐私接口、跨进程超时、文档路径和第三方许可证。
- 只响应系统事件，不轮询；跨进程调用都带超时。检查脚本只拦得住常见写法。
- 假切换无法靠回读发现：验收输入法切换要看实际打出的字。
- 借用他人代码时保留来源和许可证声明（本项目是 GPL-3.0）。
- Windows 公开分发前须补齐代码签名和多键盘布局输入源回归。
