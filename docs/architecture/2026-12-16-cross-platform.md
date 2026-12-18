# 架构快照：跨平台共享深核与双端外壳分治

目标设计快照，写于 2026-12-16，不随代码更新；与代码冲突时以代码为准，并报告不一致。

依据：[ADR 0001](../adr/0001-panel-in-a-separate-process.md)、[ADR 0003](../adr/0003-shared-core-split-platform-shells.md)、[实现方案](../spec.md)。取代 [2026-12-15-overview.md](2026-12-15-overview.md)。`crates/pilot`、`platforms/macos/` 与独立工作区 `platforms/windows/{common,core,panel,installer}` 按本快照组织（实验探测器位于 `platforms/windows/spikes/windows.c`，Windows 一键构建与本地部署脚本位于 `platforms/windows/{build-windows.sh,install-local.sh}`）。

## 组件

| 名称 | 类型 | 职责 | 代码路径 |
| --- | --- | --- | --- |
| 规则引擎 | 共享 Rust 核心 | 按场景、规则、全局模式与分离的离开/进入状态算出输入目标与计数 | `crates/pilot/src/engine.rs` |
| 跨平台存储 | 共享 Rust 核心 | 读写并校验规则与状态文件，内部按 Unix/Windows 隔离路径、锁、防重解析点与错误 5/32 重试 | `crates/pilot/src/store/` |
| 面板视图模型 | 共享 Rust 核心 | 聚合 7 天趋势、估算节省时间、规则排序、缺失输入源标记与规则编辑命令（零 UI、零 tokio） | `crates/pilot/src/panel_model.rs` |
| macOS 常驻核心 | macOS 独立进程 | 运行 AppKit 菜单栏循环、私有 TSM/回退切换、Chrome AX 分区与 Sparkle 更新 | `platforms/macos/core/`、`platforms/macos/native/`、`platforms/macos/vendor/MacIMEKitC/` |
| macOS 设置面板 | macOS 独立进程 | 使用 Native Shell `0.9.0` 渲染设置与统计页，调用共享视图模型，关窗退出 | `platforms/macos/panel/` |
| Windows 平台公共层 | Windows 共享库 | 零第三方依赖封装焦点穿透（UWP `CoreWindow`、新版记事本 `RichEditD2DPT`）、全小写 `.exe` 标识、TSF/IMM 读写、应用目录与文件监听 | `platforms/windows/common/` |
| Windows 常驻核心 | Windows 独立进程 | 运行 Win32 消息循环与托盘、`SetWinEventHook`、缓存焦点句柄离开回读、可选 Chrome UIA 与退出协调 | `platforms/windows/core/` |
| Windows 设置面板 | Windows 独立进程 | 使用 Native Shell `0.9.0` 消费共享视图模型渲染两页界面（适配右上角原生窗口按钮间距与多尺寸品牌图标），关窗退出 | `platforms/windows/panel/` |
| Windows 安装与卸载器 | Windows 自包含程序 | 零外部依赖构建 `TypePilot-win-Setup.exe` 与 `uninstall.exe`，支持高 DPI 图形界面或静默安装至用户目录、创建桌面与开始菜单快捷方式并注册卸载项 | `platforms/windows/installer/` |
| 规则文件 | 本地 JSON 文件 | 保存暂停开关、全局模式、应用与区域规则，由托盘或面板加锁原子替换 | 系统应用数据目录 `rules.json` |
| 状态文件 | 本地 JSON 文件 | 保存自动记忆与每日应用计数，仅由常驻核心在空闲时批量写入 | 系统应用数据目录 `state.json` |

## 关系

| 起点 | 终点 | 动作 | 协议或数据 |
| --- | --- | --- | --- |
| macOS 常驻核心 | 规则引擎 | 焦点变更时提交应用标识、区域、当前状态与离开状态 | 进程内调用（经薄 FFI 桥） |
| macOS 常驻核心 | 跨平台存储 | 收到规则变更通知时重载，空闲或退出时异步保存状态 | 进程内调用，读写 JSON 文件 |
| Windows 常驻核心 | 规则引擎 | 焦点变更时提交应用标识、区域、可选旧窗口离开态与新窗口进入态 | 进程内 Rust 强类型调用 |
| Windows 常驻核心 | 跨平台存储 | 收到目录变更通知时重载，空闲时带退避重试写入状态 | 进程内 Rust 调用，读写 JSON 文件 |
| macOS 设置面板 | 面板视图模型 | 提交规则编辑命令并获取渲染所需规则与统计视图 | 进程内 Rust 调用 |
| Windows 设置面板 | 面板视图模型 | 提交规则编辑命令并获取渲染所需规则与统计视图 | 进程内 Rust 调用 |
| 面板视图模型 | 跨平台存储 | 加锁重读并原子写回规则，只读状态与记忆 | 进程内 Rust 调用 |
| 跨平台存储 | 规则文件 | 校验字段后写临时文件、同步落盘并原子替换 | 本地文件 I/O 与文件锁 |
| 跨平台存储 | 状态文件 | 校验字段后写临时文件、同步落盘并原子替换 | 本地文件 I/O |
| Windows 常驻核心 | Windows 平台公共层 | 解析前台与子窗口焦点目标、回读离开窗口状态并执行 TSF/IMM 切换 | 进程内 Rust 调用 |
| Windows 设置面板 | Windows 平台公共层 | 枚举输入源与应用图标、打开 `.exe` 选择器、监听数据目录变更 | 进程内 Rust 调用 |
| macOS 常驻核心 | macOS 设置面板 | 用户点击托盘时拉起面板，更新或退出前通知关闭 | 系统应用启动服务 |
| Windows 常驻核心 | Windows 设置面板 | 用户点击托盘或 `--open-panel` 时拉起或前置面板，退出前发命名事件通知关闭 | Win32 子进程与命名事件 |
| Windows 安装与卸载器 | Windows 常驻核心 / 设置面板 | 优雅停止旧实例、写入程序与多尺寸图标、创建快捷方式并在安装完成后拉起常驻核心 | 本地文件部署、注册表与命名事件 |

## 边界

- `crates/pilot` 严禁依赖任何界面框架、异步运行时、Objective-C 或 Win32 窗口/事件循环接口。
- 平台常驻核心不强行抽象统一运行时 trait；`platforms/macos/` 与 `platforms/windows/` 互不依赖，各自管理打包、签名与更新。
- 根 `Cargo.toml` 设 `default-members = ["crates/pilot"]` 与 `exclude = ["platforms/windows"]`，macOS crate 在非 macOS 目标下通过条件依赖与 `CARGO_CFG_TARGET_OS` 守卫早退；`platforms/windows/Cargo.toml` 作为独立 Cargo Workspace 通过路径依赖引用 `crates/pilot`，保持根 `Cargo.lock` 摘要不变。
- 状态文件仍仅由常驻核心写，规则文件由托盘和面板加锁写；窗口标题、网址与输入内容不进入存储。
