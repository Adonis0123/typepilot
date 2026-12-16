# 怎样判定切换真的有用

## 先分清三个问题

| 使用时看到什么 | 对应问题 |
| --- | --- |
| 切回终端，菜单栏显示拼音 | 输入源选择。需要按应用匹配。 |
| 微软拼音始终选中，有时打英文 | 输入模式。还要看窗口所在线程。 |
| 图标已变，首字仍然错 | 假切换。必须由独立的前台输入框验收。 |

原始需求强调切换应用后就能直接打字。先保证前台应用收到正确输入，再看速度。单测、计数和菜单栏都无法证明首字正确。

## 哪些词会改变实现

按影响排序。最后一列是可以直接提出的要求。

| 术语和出处 | 对应需求 | 可验收的要求 |
| --- | --- | --- |
| [Keyboard input source](https://github.com/harukawu/MacIMEKit) 是系统可选的键盘布局或输入法。 | 切到应用就能用 | 按稳定标识存规则。系统删掉输入源后显示缺失，保持当前状态。 |
| [TSM port](https://github.com/laishulu/macism/pull/35) 让持有键盘焦点的进程处理输入法切换。 | 首字正确 | 在独立窗口打固定键码，按实际提交的字判定。 |
| [IME mode](https://learn.microsoft.com/en-us/windows/win32/w8cookbook/ime-mode-model-changed-from-per-user-to-per-thread) 是输入法内部按线程保存的状态。 | 拼音里的中英文 | 分开保存输入源和可选模式，离开窗口后核对旧线程。 |
| [Switch](https://reactivex.io/documentation/operators/switch.html) 表示后来的请求取代旧请求。 | 连续切换应用 | 把旧回复延迟到下一个场景，计数仍须正确。 |
| [AXEnhancedUserInterface](https://www.chromium.org/developers/design-documents/accessibility/) 是 Chromium 判断是否开启无障碍支持的信号之一。 | Chrome 不变慢 | 分区默认关闭。开启后也不设置此属性。 |
| [WM_INPUTLANGCHANGEREQUEST](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-inputlangchangerequest) 是窗口可拒绝的布局请求。 | Windows 应用适配 | 分开统计发送成功和实际布局生效。 |
| [SendMessageTimeoutW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendmessagetimeoutw) 限制等待目标窗口回复的时间。 | 窗口无响应 | 针对单个窗口发送，每次最多等待 50 ms。 |
| [Percentile](https://sre.google/sre-book/monitoring-distributed-systems/) 是按耗时排序后指定位置的值。 | 很快 | 报告 p95，即第 95 百分位的耗时。失败另列，分开测首字和内部函数。 |
| [try_lock](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) 尝试取得文件独占锁，忙时立即返回。 | 托盘和面板同时改 | 拿锁后重读再改一个字段，抢不到锁时不覆盖。 |

## 可以借鉴的其他领域

- 响应式编程里的 Switch 能解释快速切换。已送到系统的请求无法撤回，所以还要在发送前核对进程。
- 可靠性工程用 Percentile 观察偶发慢请求。这里还要单独统计错字和丢键。再快的错误也不能算成功。
- 文件并发控制里的 try_lock 避免两个编辑者互相覆盖。锁不会让错误数据变正确，覆盖前仍需校验。

## 实验顺序与改写后的任务

专业验收还会看密码框污染记忆、第三个应用插入、用户刚手动改过和系统刚移除输入源等情况。
原始证据是系统激活事件、调用的起止时刻、实验窗口提交的首字和进程的物理内存占用。输入内容不进入日志。

用 Rust 编写事件驱动的 TypePilot。按区域、应用、全局模式依次选择输入目标。每次操作前确认焦点，用户手动更改后等离开再处理。用独立的 NSTextView 比较直接调用、TSM 和临时窗口，用真实 Windows 11 窗口比较布局与输入模式。选择实测首字正确、p95 更低的路径。记录常驻进程与面板各自的成本。不能测出的结论标为 UNVERIFIED。

“100 倍”需要同设备、同输入源、同一批应用的对照试验。速度用对照组 p95 除以 TypePilot p95。易用性分别看首次设规则的操作数、任务完成率和误切后纠正次数。没有同口径数据时不合成一个倍数。
