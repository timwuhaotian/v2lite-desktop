---
name: v2lite
description: 极简液态玻璃——一个巨型玻璃开关控制全局 TUN 代理，液态光注入即已连接。
colors:
  accent: "#4B4EE7FF"
  live: "#12A98CFF"
  live-text: "#0A7A62FF"
  amber: "#D69A2EFF"
  amber-text: "#8A5E10FF"
  danger: "#D1443EFF"
  danger-text: "#B22B22FF"
  glass: "#FFFFFFA3"
  glass-strong: "#FFFFFFC7"
  sheet: "#F2F5FBFF"
  edge-light: "#FFFFFFE0"
  edge-dark: "#1B223012"
  ink: "#1B2230FF"
  ink-soft: "#454E63FF"
  ink-faint: "#3D4759FF"
  field-violet: "#6D5BF252"
  field-teal: "#2FB8A847"
  field-apricot: "#F2A45B42"
  field-day: "#F3F6FC59"
typography:
  metric:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "26px"
    fontWeight: 700
  status:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "24px"
    fontWeight: 700
  sheet-title:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "17px"
    fontWeight: 700
  node-title:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "15px"
    fontWeight: 600
  label-lg:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "14px"
    fontWeight: 600
  body:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  hint:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "12px"
    fontWeight: 400
  micro:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "11px"
    fontWeight: 400
rounded:
  panel: "16px"
  row: "12px"
  pill: "9999px"
spacing:
  rhythm-toggle: "14px"
  rhythm-status: "16px"
  rhythm-card: "18px"
  frame-x: "28px"
  frame-top: "50px"
  frame-bottom: "24px"
components:
  toggle:
    backgroundColor: "{colors.glass-strong}"
    rounded: "{rounded.pill}"
    height: "120px"
    width: "364px"
  toggle-knob:
    backgroundColor: "{colors.glass-strong}"
    rounded: "{rounded.pill}"
    size: "100px"
  glass-panel:
    backgroundColor: "{colors.glass}"
    rounded: "{rounded.panel}"
    padding: "6px"
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "#FFFFFF"
    rounded: "{rounded.pill}"
    padding: "9px 22px"
    typography: "{typography.body}"
  button-ghost:
    textColor: "{colors.ink-soft}"
    rounded: "{rounded.pill}"
    padding: "9px 18px"
    typography: "{typography.body}"
  hint-pill:
    backgroundColor: "{colors.glass}"
    textColor: "{colors.ink-faint}"
    rounded: "{rounded.pill}"
    padding: "5px 14px"
    typography: "{typography.micro}"
  node-row:
    rounded: "{rounded.row}"
    height: "42px"
    padding: "0 14px"
    typography: "{typography.body}"
  import-sheet:
    backgroundColor: "{colors.sheet}"
    rounded: "{rounded.panel}"
    width: "364px"
---

# Design System: v2lite · 极简液态玻璃

## Overview

**Creative North Star: "窗口即开关（The Window Is the Switch）"**

整个产品就是一个物理玻璃开关：开 = 系统全局 TUN 上网，关 = 一切复原。窗口不是"装着开关的控制面板"，窗口本身就是开关。除此之外只有一个数字（真延迟 ms）和一次文本导入，任何协议、端口、路由都不出现。

视觉世界是「极简液态玻璃」：磨砂半透明玻璃面板悬浮在缓慢流动的双层环境色场（暮紫 / 海青 / 暖杏 / 白昼光）之上，窗口 Blurred 背景让桌面真实透出。所有深度靠玻璃透明度和 1px 内缘亮线（顶亮底暗）表达，不靠重阴影。签名动作是巨型玻璃药丸开关的「液态注入」：渐变光随进度填满玻璃，一道柔光随进度滑过，失败时开关回拨——开关不说谎。

密度克制、留白慷慨（外框 28/50/24，块间 14/16/18），系统字体栈，只用状态色做状态工作。已确认的视觉反面：v2rayN 式的服务器仪表盘、面板套面板、参数表。

**Key Characteristics:**
- 磨砂玻璃面 + 1px 内缘亮线（顶亮底暗，两端内缩 12px）构成全部容器
- 双层环境色场慢摆（渐变角 ±7°，约 33s 一周期），玻璃面透出底下色场
- 状态色做真实工作：青绿已连接、琥珀连接中、暖红失败、关闭中性
- 巨型玻璃药丸开关是屏幕最大对象（364×120，旋钮 100）
- 「液态注入」渐变填充 + 随进度滑动的柔光，400ms lerp(0.22)
- 小字永不裸压环境色场：底部提示胶囊（玻璃底衬）即为此而生

## Colors

调色板由「墨色文字 + 半透明玻璃 + 一条状态色 + 一片环境色场」组成。token 表（与 frontmatter 同源同值；RGBA 为 8 位 hex，RRGGBBAA）：

### Primary
| token | hex | 角色与用法 |
|---|---|---|
| `accent` 液态紫蓝 | `#4B4EE7FF` | 品牌强调：logo 渐变端点、选中节点圆点、「导入」按钮底、液态光标、开关填充渐变的终点。全场唯一强调色。 |
| `live` 液态青绿 | `#12A98CFF` | 已连接：开关液态填充渐变起点、logo 渐变起点。 |
| `amber` 琥珀光 | `#D69A2EFF` | 连接中：开关液态填充渐变起点（Starting）。 |
| `danger` 暖红 | `#D1443EFF` | 失败：开关液态填充渐变起点（Failed）。 |

### Secondary
| token | hex | 角色与用法 |
|---|---|---|
| `live-text` | `#0A7A62FF` | 「已保护」状态词、已连接时的延迟数字（比 `live` 深一档，保证文字对比度）。 |
| `amber-text` | `#8A5E10FF` | 「正在开启…」状态词。 |
| `danger-text` | `#B22B22FF` | 「连接失败」状态词、错误提示行（主视图与浮层内）。 |

### Neutral
| token | hex | 角色与用法 |
|---|---|---|
| `glass` 玻璃填充 | `#FFFFFFA3`（白 64%） | 卡片/列表/提示胶囊的默认玻璃填充。 |
| `glass-strong` 强化玻璃 | `#FFFFFFC7`（白 78%） | 英雄控件：开关槽、旋钮、「粘贴配置」按钮、导入文本域底。 |
| `sheet` 实玻璃 | `#F2F5FBFF` | 导入浮层面板填充（不透明，盖住底层文字，见 Deviations b）。 |
| `edge-light` 内缘亮线 | `#FFFFFFE0` | 玻璃面 1px 边框 + 内缘顶线。 |
| `edge-dark` 内缘暗线 | `#1B223012` | 玻璃面内缘底线、幽灵按钮描边。 |
| `ink` 主文字 | `#1B2230FF` | 节点名、当前节点名、按钮文字、Off 状态词。 |
| `ink-soft` 次级文字 | `#454E63FF` | 品牌字、状态提示、列表延迟数字、幽灵按钮文字。 |
| `ink-faint` 弱化文字 | `#3D4759FF` | 字段标签、地址行、占位符、空态提示、提示胶囊。 |

### Tertiary（环境色场）
| token | hex | 角色与用法 |
|---|---|---|
| `field-violet` 暮紫 | `#6D5BF252` | 色场层 A 渐变终点。 |
| `field-teal` 海青 | `#2FB8A847` | 色场层 B 渐变起点。 |
| `field-apricot` 暖杏 | `#F2A45B42` | 色场层 B 渐变终点。 |
| `field-day` 白昼光 | `#F3F6FC59` | 色场层 A 渐变起点。 |

色场两层叠加：层 A `field-day → field-violet`（角 140°±7°），层 B `field-teal → field-apricot`（角 320°±7°，相位 +2.1）。两角各自随漂移正弦慢摆 ±7°。

### Named Rules
**The State-Color Rule.** 状态色只做状态工作：青绿=已连接、琥珀=连接中、暖红=失败、中性=关闭。同一时刻只有一种状态色在场；状态色不得用于装饰。

**The Glass-Backing Rule.** 任何直接压在环境色场上的小字必须坐玻璃底衬（`glass` 填充 + `edge-light` 1px 描边的胶囊）。其余所有文字一律落在玻璃面板内。对比度不许随壁纸翻车。

## Typography

**Display Font:** SF Pro Text（macOS）/ Segoe UI Variable Text（Windows）/ Inter（其他 fallback）
**Body Font:** 同上（单一系统字体栈，不混排）

**Character:** 全场一个系统 UI 字体栈，靠字号与字重拉层级，绝不靠字体个性。数字（延迟 ms）与文字同栈，右对齐定宽列，读起来像仪表读数。

### 字号阶 token 表

| 层级 | 字号 | 字重 | 用途 |
|---|---|---|---|
| `metric` | 26px | 700 | 当前节点延迟大数字（右列，定宽 88px 右对齐）。 |
| `status` | 24px | 700 | 状态词（未连接/正在开启…/已保护/连接失败）。 |
| `sheet-title` | 17px | 700 | 导入浮层标题「粘贴配置」。 |
| `node-title` | 15px | 600 | 当前节点名。 |
| `label-lg` | 14px | 600 | 品牌字「v2lite」、「粘贴配置」按钮文字。 |
| `body` | 13px | 400 | 节点列表行名、「取消/导入」按钮文字。 |
| `hint` | 12px | 400 | 状态提示语、列表延迟数字、空态提示。 |
| `micro` | 11px | 400 | 字段标签（当前节点/地址）、格式说明、错误行、提示胶囊。 |

### Named Rules
**The Heavy-Numbers Rule.** 只有状态词、延迟数字、浮层标题用 Bold（700）；品牌与按钮 Semibold（600）；其余 Regular（400）。字重最多三级。

## Layout

固定单窗口，无响应式：窗口 **420×660**（不可缩放，`window_min_size` 同值），窗口背景 `WindowBackgroundAppearance::Blurred`（桌面真实透出）。无标题栏（macOS 透明标题栏，红绿灯点位 20,22）。

外框与纵向节奏（单一节奏，值即 token）：

| token | 值 | 位置 |
|---|---|---|
| `frame-x` | 28px | 内容左右外框（开关 364 = 420 − 2×28）。 |
| `frame-top` | 50px | 顶部留白（让出红绿灯）。 |
| `frame-bottom` | 24px | 底部留白。 |
| `rhythm-toggle` | 14px | 品牌行 → 开关。 |
| `rhythm-status` | 16px | 开关 → 状态块。 |
| `rhythm-card` | 18px | 状态块 → 当前节点卡。 |

其余纵向：当前节点卡 → 节点列表 12px，列表 → 错误行 4px，错误行之后弹性留白，底部按钮区（粘贴按钮 220×46 → 提示胶囊 8px）。

纵向顺序（自上而下）：品牌行（logo 圆点 22px + v2lite）→ 巨型开关 → 状态块（状态词 24px 居中 + 提示 12px 居中）→ 当前节点卡（76px 高）→ 节点列表（150px 高，可滚动）→ 底部按钮区。

## Elevation & Depth

混合策略：轻微阴影 + 玻璃透明度 + 1px 内缘亮线。所有玻璃面（面板、开关槽、旋钮、实心按钮、logo 圆点）统一 GPUI `shadow_lg()`，只提供"浮起一点"的暗示；真正的层次感来自玻璃面透出的环境色场与 1px 内缘亮线（顶亮底暗）。卡片不加重阴影。

### Shadow Vocabulary
- **`glass-lift`**（GPUI `shadow_lg()`，glass.rs `panel()` 与开关/旋钮/按钮同源）：所有玻璃面与可点按钮的唯一阴影词汇。只此一档，不存在更深的阴影。

### Named Rules
**The Edge-Line Depth Rule.** 卡片的深度靠内缘亮线（顶 `edge-light`、底 `edge-dark`）表达，不靠阴影。阴影只允许 `glass-lift` 一档。

## Shapes

全部容器圆角 16px（`rounded-2xl`）：玻璃面板、当前节点卡、节点列表、导入浮层。列表行与文本域用 12px（`rounded-xl`）。所有可点的东西——开关槽、旋钮、「粘贴配置」、「导入/取消」、底部提示胶囊、状态圆点——一律全圆药丸/圆（`rounded-full`）。窗口本身 420×660 无框圆角窗口。

### Named Rules
**The Pill Rule.** 可交互元素没有方角：按钮、开关、胶囊一律全圆（9999px）。方角只属于大型容器（16px）。

## Components

### 巨型玻璃开关（签名组件）
- **Shape:** 全圆药丸，364×120；旋钮 Ø100，内边距 10px，行程 244px。
- **材质:** 槽与旋钮 `glass-strong` + 1px `edge-light` + `shadow_lg`。
- **液态注入（签名动作）:** 进度渐变填充从左侧生长：宽 (364−10)×progress，高 110，透明度 0.9×progress，渐变 90°「状态色 → `accent`」。一道 70px 柔光（白 → `#FFFFFFB8`）随进度滑过，仅在 0.01<progress<0.99 时可见（透明度 0.8）。动画：每 16ms 帧 `progress += (target−progress)×0.22`，|Δ|<0.01 收尾，约 400ms。
- **失败回拨:** 连接失败时 progress 回 0——开关不说谎，旋钮必须回到真实位置。

### 状态机与状态色映射
| 状态 | 状态词 | 提示语 | 状态词色 | 提示色 | 开关填充渐变起点 |
|---|---|---|---|---|---|
| Off | 未连接 | 点一下开关，开始全局上网（空节点：先粘贴一段配置，再打开开关） | `ink` | `ink-soft` | （progress=0 不可见） |
| Starting | 正在开启… | 第一次开启会请求系统密码授权 | `amber-text` | `ink-soft` | `amber` |
| On | 已保护 | 全部流量已经走代理 | `live-text` | `ink-soft` | `live` |
| Failed | 连接失败 | 错误原文一句人话 | `danger-text` | `danger-text` | `danger` |

迁移：Off/Failed ─点开关→ Starting ─成功→ On，─失败→ Failed（回拨）；On/Starting ─点开关→ Off（渐隐回 0）。On 时换节点或重新导入 = 整条隧道静默重启（Off → Starting），用户不必懂发生了什么。无节点时点开关自动打开导入浮层。

### 玻璃面板（卡片）
- **Corner Style:** 16px。**Background:** `glass`（64% 白）。
- **Shadow Strategy:** 仅 `glass-lift`；深度靠内缘亮线（顶 `edge-light` 1px / 底 `edge-dark` 1px，两端各内缩 12px 避开圆角）。
- **Border:** 1px `edge-light` 全圈。**Internal Padding:** 列表 6px，当前节点卡左右 16px。

### 当前节点卡
76px 高玻璃面板：左列 micro 标签「当前节点」+ 节点名（15/600）+ 地址行（11，`ink-faint`）；右列延迟大数字（26/700，定宽 88px 右对齐，On 时 `live-text` 否则 `ink`）。

### 节点列表与行
150px 高玻璃面板，内距 6px，行间 2px，可滚动。行 42px 高、12px 圆角、左右 14px：左 7px 圆点（选中 `accent`，未选 `#1B223026`）+ 名称（13px）；右 58px 定宽延迟列（12px，On 且选中时 `live-text`，有数据 `ink-faint`，无数据「—」）。选中行底 `#FFFFFF8C`。

### 按钮
- **Shape:** 全圆药丸。
- **主按钮（导入）:** 底 `accent`、字白（13px）、`shadow_lg`、内距 9px 22px。
- **幽灵按钮（取消）:** 透明底 + 1px `edge-dark` 描边、字 `ink-soft`（13px）、内距 9px 18px。
- **粘贴配置按钮:** 220×46 全圆药丸，`glass-strong` + 1px `edge-light` + `shadow_lg`，字 14/600 `ink`。

### 底部提示胶囊（对比度底衬）
`glass` 底 + 1px `edge-light` 描边、全圆、内距 5px 14px、11px `ink-faint`。存在理由就是 The Glass-Backing Rule：它坐在裸色场之上，必须有玻璃底衬。

### 导入浮层
全窗遮罩 `#1B223052`（吸收点击）+ 面板（top 96 / left 28 / 宽 364 / 内距 18 / 纵向间距 12）。面板为实玻璃 `sheet`（见 Deviations b），16px 圆角、内缘亮线。内含：标题（17/700）、文本域（150px 高、12px 圆角、1px `edge-light`、底 `#FFFFFFA3`；占位「在这里粘贴（⌘V/Ctrl+V）v2rayN 分享链接，一行一个」；液态光标 = 文字末尾空格以 `accent` 底 + `glass-strong` 字着色）、格式说明（11）、错误行（11，`danger-text`）、「取消 + 导入」按钮行。

### 品牌行
22px 渐变圆点（120° `accent`→`live`，`shadow_lg`）+「v2lite」（14/600，`ink-soft`）。

## Do's and Don'ts

### Do:
- **Do** 状态色只用于状态（The State-Color Rule）：一屏只出现当前状态的一种状态色。
- **Do** 裸压环境色场的小字一律坐玻璃底衬（The Glass-Backing Rule），照底部提示胶囊的样式做。
- **Do** 玻璃内缘亮线一律顶亮底暗（`edge-light`/`edge-dark`），两端内缩 12px 避开圆角。
- **Do** 玻璃填充只用三档：面板 `glass`（64% 白）、英雄控件 `glass-strong`（78% 白）、导入浮层 `sheet`（不透明）。
- **Do** 动画一律 400ms 量级 lerp(0.22)/16ms 帧；开关位置永远反映真实状态（失败回拨）。
- **Do** 出错只给一句人话中文提示（11px `danger-text`），不给日志。

### Don't:
- **Don't** 让开关停在与真实隧道状态不符的位置——开关不说谎。
- **Don't** 给卡片加重阴影或第二档阴影；深度靠玻璃与内缘线。
- **Don't** 把文字直接画在环境色场而没有玻璃底衬。
- **Don't** 在同一玻璃体系里混出第四档玻璃填充或自造渐变色场角度。
- **Don't** 把技术参数（协议/端口/路由/TUN）画进界面。
- **Don't** 用状态色做装饰、渐变或品牌图形。

## Deviations

对 `.impeccable/surfaces/crates-v2lite-src-app-rs.md` 方向契约的已记录偏差：

- **(a) 状态词位置。** 契约 FIRST VIEWPORT：「顶部：小标识 + 状态词」。实际：顶部只有小标识（渐变圆点 + v2lite），状态词（24px）置于开关正下方。理由：THESIS「窗口本身就是开关」——状态词是开关的直接反馈，必须紧贴开关；顶部行只留身份。
- **(b) 导入浮层用不透明实玻璃。** 契约：一切玻璃透出环境色场。实际：导入面板填充 `sheet`（`#F2F5FBFF`，不透明）。理由：半透明会让浮层文字与底层节点文字叠字，可读性优先。
- **(c) 未证项（如实记录）。** ON 态（已连接）截图缺失（需管理员授权，TUN 端到端未跑通）；Windows 构建未验证；TUN 端到端未验证。现有 6 张 macOS 截图（off/empty/import/starting/failed + 含授权弹窗全屏）见 `.impeccable/review/PROVENANCE.md`。
- **(d) 尺寸微调。** 契约写 420×600、开关约 300×120；实现为窗口 420×660、开关 364×120（铺满 28px 外框）。开关变宽以配 THESIS「窗口就是开关」。

## Platform Notes

| 项 | macOS | Windows |
|---|---|---|
| 字体 | SF Pro Text | Segoe UI Variable Text |
| 粘贴快捷键 | ⌘V（`cmd-v`） | Ctrl+V（`ctrl-v`） |
| TUN 提权 | osascript `do shell script … with administrator privileges`（系统授权框，一次） | PowerShell `Start-Process -Verb RunAs`（UAC）——未验证 |
| 窗口 | 透明标题栏 + `WindowBackgroundAppearance::Blurred`（桌面透出），红绿灯 (20,22) | 同尺寸 420×660 固定，Blurred 行为未验证 |

其余视觉行为两平台一致。兜底字体 Inter（非 macOS/Windows 构建）。
