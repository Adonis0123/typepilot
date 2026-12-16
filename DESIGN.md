---
name: TypePilot
description: macOS 面板采用朱橙侧栏方案。应用名在左，输入源在右。
colors:
  paper: "#fdfdfd"
  paper-dark: "#29292b"
  ink: "#242425"
  ink-dark: "#f3f3f3"
  sub: "#636365"
  sub-dark: "#cdcbca"
  rule: "#eaeaec"
  rule-dark: "#414143"
  rail: "#f2f2f3"
  rail-dark: "#39393c"
  selected: "#ffffff"
  selected-dark: "#4c4c50"
  pill: "#f1f1f2"
  pill-dark: "#353537"
  hover: "#f3f3f4"
  hover-dark: "#404042"
  tint: "#fce8e1"
  tint-dark: "#5b492d"
  accent: "#c9421b"
  accent-dark: "#ffd078"
  tag: "#bb3c17"
  tag-dark: "#ffd078"
  bright: "#ed572c"
  bright-dark: "#f9b844"
  fill: "#c9421b"
  fill-dark: "#f9b844"
  on-fill: "#ffffff"
  on-fill-dark: "#36290d"
  white: "#ffffff"
  bar: "#d6d6d9"
  bar-dark: "#56565a"
  warn: "#ad3a15"
  warn-dark: "#ffd078"
  menu-focus: "#f1f1f2"
  menu-focus-dark: "#48484a"
  track-off: "#959598"
  track-off-dark: "#757578"
typography:
  heading:
    fontFamily: "system-ui"
    fontSize: "22px"
    fontWeight: 600
  brand:
    fontFamily: "system-ui"
    fontSize: "19px"
    fontWeight: 600
  metric:
    fontFamily: "system-ui"
    fontSize: "15px"
    fontWeight: 600
  section:
    fontFamily: "system-ui"
    fontSize: "14px"
    fontWeight: 600
  app:
    fontFamily: "system-ui"
    fontSize: "14px"
    fontWeight: 500
  nav-selected:
    fontFamily: "system-ui"
    fontSize: "13.5px"
    fontWeight: 600
  menu-selected:
    fontFamily: "system-ui"
    fontSize: "13.5px"
    fontWeight: 500
  menu:
    fontFamily: "system-ui"
    fontSize: "13.5px"
    fontWeight: 400
  control:
    fontFamily: "system-ui"
    fontSize: "13px"
    fontWeight: 500
  body:
    fontFamily: "system-ui"
    fontSize: "13px"
    fontWeight: 400
  segment:
    fontFamily: "system-ui"
    fontSize: "12.5px"
    fontWeight: 400
  hint:
    fontFamily: "system-ui"
    fontSize: "12px"
    fontWeight: 400
  caption:
    fontFamily: "system-ui"
    fontSize: "11px"
    fontWeight: 400
  mark:
    fontFamily: "system-ui"
    fontSize: "10.5px"
    fontWeight: 600
rounded:
  mark: "4.5px"
  segment: "6px"
  search: "7px"
  control: "8px"
  action: "9px"
  mode: "10px"
  popup: "13px"
spacing:
  popup: "5px"
  picker-gap: "7px"
  picker-inset: "8px"
  row-gap: "10px"
  nav-inset: "12px"
  rail-inset: "13px"
  page-inset: "27px"
components:
  button-add:
    backgroundColor: "{colors.fill}"
    textColor: "{colors.on-fill}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    height: "31px"
    padding: "0 11px"
  button-add-dark:
    backgroundColor: "{colors.fill-dark}"
    textColor: "{colors.on-fill-dark}"
  nav-selected:
    backgroundColor: "{colors.selected}"
    textColor: "{colors.ink}"
    typography: "{typography.nav-selected}"
    height: "36px"
    rounded: "{rounded.action}"
    padding: "0 12px"
  source-picker:
    textColor: "{colors.ink}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    height: "30px"
    padding: "0 8px"
  source-picker-follow:
    textColor: "{colors.sub}"
    typography: "{typography.body}"
  source-picker-fixed:
    backgroundColor: "{colors.pill}"
    padding: "0 10px"
  source-picker-hover:
    backgroundColor: "{colors.hover}"
  source-picker-missing:
    textColor: "{colors.warn}"
  source-mark:
    backgroundColor: "{colors.tint}"
    textColor: "{colors.tag}"
    typography: "{typography.mark}"
    rounded: "{rounded.mark}"
    size: "17px"
  source-menu:
    backgroundColor: "{colors.paper}"
    rounded: "{rounded.popup}"
    padding: "{spacing.popup}"
  menu-item:
    textColor: "{colors.ink}"
    typography: "{typography.menu}"
    height: "32px"
    rounded: "{rounded.control}"
    padding: "0 7px"
  menu-item-selected:
    typography: "{typography.menu-selected}"
  menu-item-focus:
    backgroundColor: "{colors.menu-focus}"
  search:
    backgroundColor: "{colors.pill}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    height: "32px"
    rounded: "{rounded.search}"
    padding: "0 9px"
  switch-track:
    backgroundColor: "{colors.bright}"
    width: "32px"
    height: "20px"
    padding: "2px"
  switch-track-off:
    backgroundColor: "{colors.track-off}"
  stats-segment:
    textColor: "{colors.sub}"
    typography: "{typography.segment}"
    rounded: "{rounded.segment}"
    height: "26px"
    padding: "0 13px"
  stats-segment-selected:
    textColor: "{colors.ink}"
    backgroundColor: "{colors.selected}"
  button-retry:
    textColor: "{colors.ink}"
    rounded: "{rounded.action}"
    padding: "7px"
  button-text:
    textColor: "{colors.tag}"
    typography: "{typography.body}"
    rounded: "{rounded.action}"
---

# Design System: TypePilot

## Overview

**Creative North Star: "双语影展节目单"**

应用名和输入源像节目单上的两种片名。沿左列找应用，向右就能看到当前选择。Chrome 的地址栏和网页各占一行，右端箭头与应用行对齐。

雾银侧栏把导航和开关放在固定位置。主区保留一张连续的规则表。浅色用朱橙，深色用琥珀。配色随系统变化，两列的位置保持不变。

**Key Characteristics:**

- 应用图标引导视线，输入源名称靠右。
- 普通下拉框平时只显示当前值、可用的标记和上下箭头。
- 勾号标出已选项，底色标出当前焦点。

## Colors

实色按钮、细线图标和小字各用不同明度的暖色。深色下，按钮文字转为深棕，开关滑块仍用白色。

### Primary

| 用途 | 浅色 | 深色 |
| --- | --- | --- |
| 主按钮和「文」字片 | 朱橙 `#c9421b` | 琥珀 `#f9b844` |
| 主按钮和「文」字片的文字 | `#ffffff` | `#36290d` |
| 选中图标、勾号、键盘焦点框 | `#c9421b` | `#ffd078` |
| 开启的开关、今天非零的柱条 | `#ed572c` | `#f9b844` |
| 文字按钮和输入源标记文字 | `#bb3c17` | `#ffd078` |
| 输入源标记和全局模式图标的底色 | `#fce8e1` | `#5b492d` |
| 读取失败、输入源已移除 | `#ad3a15` | `#ffd078` |

「启动」「打开辅助功能设置」和无匹配时的「选择其他应用…」均用文字按钮色。浅色下，它比图标色更深。

### Neutral

| 用途 | 浅色 | 深色 |
| --- | --- | --- |
| 内容和弹出菜单 | 冷瓷 `#fdfdfd` | 岩灰 `#29292b` |
| 侧栏 | 雾银 `#f2f2f3` | `#39393c` |
| 正文 / 辅助文字 | `#242425` / `#636365` | `#f3f3f3` / `#cdcbca` |
| 分隔线 / 常规柱条 | `#eaeaec` / `#d6d6d9` | `#414143` / `#56565a` |
| 当前页和选中的统计范围 | `#ffffff` | `#4c4c50` |
| 全局模式、耗时、搜索框底色 | `#f1f1f2` | `#353537` |
| 控件悬停 / 菜单焦点 | `#f3f3f4` / `#f1f1f2` | `#404042` / `#48484a` |
| 关闭的开关轨道 | `#959598` | `#757578` |

**The Selection Rule.** 移动菜单焦点时，勾号留在已选项旁。只有确认新选择才移动勾号。

## Typography

面板使用 macOS 系统无衬线字体。系统负责中英文字体回退、行高和字距。文档中的 `px` 对应原生布局点，预览按同一数值绘制。

### Hierarchy

- 页标题用 22 点半粗体，侧栏产品名用 19 点半粗体。
- 统计值用 15 点半粗体。全局模式标题用 14 点半粗体，应用名用 14 点中等字重。
- 菜单项用 13.5 点常规体，已选项改用中等字重。侧栏当前页用 13.5 点半粗体。
- 指定的输入源用 13 点中等字重，跟随选项用 13 点常规体。统计范围用 12.5 点。
- 列名和提示用 12 点，记忆说明与图表标签用 11 点。输入源标记用 10.5 点半粗体。

## Layout

窗口默认 772 × 524 点，最小 680 × 462 点。侧栏固定宽 195 点，左右各留 13 点。顶部为系统窗口按钮留 44 点。主区随窗口伸缩，两侧各留 27 点。

标题区高 76 点。全局模式行至少高 67 点，列名区高 39 点。应用行高 52 点，图标宽 35 点，图标和名称间隔 11 点。Chrome 子行高 35 点，左缩进 46 点。列表独立滚动，页脚高 42 点。

## Elevation & Depth

应用行之间只画 1 点分隔线。选中导航、统计范围、字片和开关滑块使用小阴影。下拉菜单和分区说明使用大阴影，另有 1 点边框。

### Shadow Vocabulary

| 原生样式 | 等效预览值 |
| --- | --- |
| `shadow_sm` | `0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1)` |
| `shadow_lg` | `0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)` |

## Shapes

输入源标记圆角为 4.5 点，搜索框为 7 点。行内下拉框与主按钮用 8 点，侧栏导航用 9 点，弹出菜单用 13 点。

侧栏标志由两张 25 点见方的字片叠成。白色「A」字片向左转 10°，前面的「文」向右转 8°。TypePilot 应用图标由 AppKit 绘制。列表按需读取系统应用图标，缺图时用应用名首字。其余图标沿 24 × 24 网格画圆头矢量线。

## Components

### Navigation

侧栏保留「应用规则」和「切换统计」。导航项高 36 点，两项相距 4 点。选中项同时改变图标颜色、字重和底色。底部开关轨道为 32 × 20 点，白色滑块直径 16 点。暂停后，页脚显示「已暂停自动切换」。核心未运行时，原位提供「启动」。

### Buttons & Search

「添加应用」位于标题右侧。按钮高 31 点，左右各留 11 点。加号宽 15 点，与文字相隔 4 点。悬停时不透明度为 89%，按下时为 72%。

搜索框高 32 点。读取期间显示「正在读取应用…」。没有匹配时提供「选择其他应用…」。读取失败时仍可从磁盘选择。新选的应用排在顶部，直接展开输入源菜单。

### Source Picker

普通下拉框高 30 点，最大宽度 196 点。两侧各留 8 点，内容间隔 7 点。全局模式和耗时选择常驻灰底，两侧各留 10 点，内容间隔 9 点。

ABC 和简体拼音分别显示「A」与「拼」。其他已指定的输入源配键盘图标。应用行显示「跟随全局」，区域行显示「跟随应用」。输入源失效时移除标记，显示「输入源已移除」。

悬停时显示浅底。展开时加 1 点轮廓。键盘焦点框宽 2 点，向外偏移 2 点。按下时不透明度为 72%，禁用时为 65%。

### Source Menu

弹出菜单右端与下拉框对齐，间距 5 点。菜单最小宽度 200 点，内边距 5 点。列表最高 265 点，单项高 32 点。每项为勾号预留 15 点，为图标预留 19 点，列间距 8 点。

跟随选项在前，接着列出输入源。「忽略此应用」只在应用菜单底部出现。打开时从上方 3 点处淡入，关闭时淡出。过渡采用 150 毫秒缓出。开启系统「减少动态效果」时跳过这段过渡。

### Statistics

「今天」和「累计」共用一个分段控件。选项高 26 点，外层留 3 点。切换范围只改变汇总值，趋势图仍显示最近 7 天。零次用 1.5 点灰线表示。侧栏整周无记录时显示「切换后显示近 7 天趋势」。

### Feedback

初次读取时保留标题、全局模式和列名。应用列表为空时提示「还没有应用，点右上角添加。」读取出错时显示原因并提供「重新读取」。统计不可用时显示「统计暂不可用」。

## Do's and Don'ts

### Do:

- **Do** 让应用行和缩进 46 点的 Chrome 子行共用右侧的箭头位置。
- **Do** 在 32 点高的菜单项里保留 15 点勾号列，避免选项名称左右跳动。
- **Do** 把「估算节省时间」和可调整的每次手动切换耗时放在同一页。

### Don't:

- **Don't** 给每个 30 点高的行内下拉框常驻灰底。
- **Don't** 用焦点底色代替勾号，也不要只靠颜色说明输入源已移除。
- **Don't** 把今天的零次记录画成亮色柱条，或把统计不可用写成零次。
