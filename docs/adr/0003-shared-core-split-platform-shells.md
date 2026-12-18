# 共享纯 Rust 深核，双端常驻外壳分治，面板先共享视图模型

TypePilot 要在单人维护下同时支持 macOS 与 Windows。两端规则、持久化契约和面板业务逻辑本质相同，但常驻主事件循环（macOS AppKit `[NSApp run]` vs Windows Win32 `GetMessageW`）、输入源与输入模式切换机制、权限边界与自动更新形态完全不同。因此采用单仓三层结构：

1. **纯 Rust 共享深核（`crates/pilot`）**：统一承载规则引擎、跨平台存储契约（`rules.json` / `state.json`）和面板视图模型（规则排序、命令校验、缺失输入源标记、7 天统计汇总），零 UI 框架、零异步运行时、零 OS 窗口依赖。
2. **双端常驻外壳分治（`platforms/macos/` 与 `platforms/windows/`）**：不为常驻运行时强造跨 OS 抽象层。macOS 保留已验收的 Objective-C 主循环与 15 MB 常驻实现；Windows 在 `platforms/windows/{common,core}` 中用零第三方依赖的纯 Rust 直连系统 DLL 并直接调用强类型 `pilot`，无需 C FFI 胶水。
3. **面板共享视图模型，双端外壳各自适配顶栏**：遵守 [ADR 0001](0001-panel-in-a-separate-process.md) 的进程隔离。经 Windows 11 4K（200% DPI）Spike 4 真机实测（冷启动首帧 `335.65 ms`、专用工作集 `18.8–19.0 MiB`，DirectWrite 排版与无边框原生标题栏按钮优于 [Slint](https://github.com/slint-ui/slint) `1.19.1`），`platforms/windows/panel` 与 macOS 面板同样采用 [Native Shell](https://github.com/longbridge/nsh) `0.9.0`，消费同一个 `pilot` 视图模型，并在各自外壳处理平台窗口按钮安全间距。
4. **状态机与标识契约去 macOS 假定**：`Engine` 拆开离开旧应用的状态（`departed: Option<Target>`）和进入新应用的状态（`entered: Target`），适配 Windows 按线程保存输入模式且旧窗口可能不可读的现实；Windows 应用标识统一规范化为全小写 `.exe` 文件名，移除共享层对 `"com.google.Chrome"` 的硬编码，全链路打通 `Target { source, mode }`。

组件与关系见[跨平台代码组织快照](../architecture/2026-12-16-cross-platform.md)。

## Considered Options

- **同 crate 内按 `#[cfg]` 混写双端常驻与面板**：前期省掉目录迁移，但两端事件循环、构建脚本与更新器纠缠在一起，容易形成浅接缝与 `cfg` 蔓延，修改 Windows 易破坏已验收的 macOS 包。
- **拆分成多个独立仓库**：物理隔离彻底，但共享数据模型每次变更都要跨仓发版同步，拉高单人维护成本。
- **把双端面板合并为单份 UI crate**：Native Shell（`0.9.0`）虽在两端真机均达标，但 macOS 左上角窗口控制按钮与 Windows 右上角窗口控制按钮、权限提示和进程拉起方式不同，面板外壳分开保留各自平台布局更清晰，也维持 ADR 0001「单端面板可随时独立替换」的边界。

## Consequences

- 根 `Cargo.toml` 设 `default-members = ["crates/pilot"]` 与 `exclude = ["platforms/windows"]`，保持已验收 macOS 工作区的根 `Cargo.lock` 摘要稳定；`platforms/windows/Cargo.toml` 作为独立 Cargo Workspace（含 `common`、`core`、`panel`、`installer`）通过路径依赖 `../../crates/pilot` 共享同一份深核源码，并由 `platforms/windows/build-windows.sh` 与 `platforms/windows/install-local.sh` 统一驱动交叉构建与本地部署。
- 根 `[profile.release]` 继续保留 `strip = "none"` 以规避 macOS 27 宏库符号对齐问题（`rust#157750`），`platforms/windows/Cargo.toml` 的 `[profile.release]` 直接启用 `strip = "symbols"`。
- 两端面板均使用 Native Shell `0.9.0` 并共享 `crates/pilot` 中的业务规则、命令校验与统计口径，仅在各自平台目录维护窗口顶栏间距与原生桥接。
- Windows 11 真机已完成五类宿主模式切换、非前台离开回读、Chrome 158 UIA 与面板框架实测；解锁桌面下的物理按键首字检验仍须在正式发行前补齐验收。

Windows 安装、切换确认和状态写入的职责见 [2026-12-17 快照](../architecture/2026-12-17-windows.md)。
