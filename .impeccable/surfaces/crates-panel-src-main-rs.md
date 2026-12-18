---
version: 1
slug: "crates-panel-src-main-rs"
primary_target: "platforms/macos/panel/src/app.rs"
related_targets: ["platforms/macos/panel/src/main.rs","platforms/macos/panel/src/picker.rs","platforms/macos/panel/src/stats.rs","platforms/macos/panel/src/visual.rs","platforms/macos/panel/src/model.rs","crates/pilot/src/panel_model.rs","platforms/macos/native/panel.m","scripts/icon.swift","target/TypePilot-design.html"]
---

# TypePilot · macOS 面板

模式为 Operate。用户在中英文应用间频繁切换。2026 年 12 月 16 日，用户在 HTML 对比中选定「朱橙 / 侧栏」。原生面板保留行内下拉选择，优先展示应用规则。深色模式沿用预览的岩灰与琥珀色。

## Direction contract

THESIS — 用双语影展节目单的对照关系组织应用名和输入源。选择哪一行，比统计数字更重要。

OWN-WORLD — 雾银侧栏，冷瓷内容面。朱橙用于主操作、勾选、今日趋势和双语字片标志。采用系统无衬线字体。输入源靠右对齐，配双向箭头。一般行内控件在悬停、展开和键盘聚焦时才出现底色或轮廓。

STORY — 在应用规则页选择全局模式，搜索添加应用，分别为 Chrome 地址栏和网页选择输入源。菜单标出已选项。左侧开关暂停切换。统计页提供今天和累计两种范围，可以调整每次切换耗时。

FIRST VIEWPORT — 默认 772 × 524 点。侧栏宽 195 点，保留系统窗口按钮、标志、两个导航项、近 7 天趋势和自动切换开关。右上角添加应用，下方是全局模式和应用列表。Chrome 子项缩进。

FORM — 第 5 个方案，双语节目单。seed:5785f6c5a9c3bb12。纸本索引的对齐方式可用，但不采用书页装饰。磁带曲目表的节奏适合分组。短视频界面逐项占满窗口不便比较。地图色块妨碍分辨状态。像素字体不便读中文。光谱色轨放大无关差异。采用节目单，保持各行同一基线，颜色只表达交互与状态。

FINISH — "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
