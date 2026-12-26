---
name: v2lite
description: 极简液态玻璃。一个开关控制全局连接，状态、节点和真实延迟就近显示。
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
  ink-faint: "#55647BFF"
  field-violet: "#6D5BF20F"
  field-teal: "#2FB8A80D"
  field-apricot: "#F2A45B0C"
  field-day: "#F3F6FC4D"
typography:
  metric:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "26px"
    fontWeight: 700
  status:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "26px"
    fontWeight: 700
  sheet-title:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "18px"
    fontWeight: 700
  node-title:
    fontFamily: "SF Pro Text, Segoe UI Variable Text, Inter, sans-serif"
    fontSize: "16px"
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
rounded:
  panel: "20px"
  row: "12px"
  pill: "9999px"
spacing:
  rhythm-status: "22px"
  rhythm-card: "24px"
  frame-x: "28px"
  frame-bottom: "28px"
components:
  toggle:
    rounded: "{rounded.pill}"
    height: "120px"
    width: "304px"
  toggle-knob:
    rounded: "{rounded.pill}"
    size: "100px"
  glass-panel:
    backgroundColor: "{colors.glass}"
    rounded: "{rounded.panel}"
    padding: "8px"
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "#FFFFFF"
    rounded: "{rounded.pill}"
    height: "38px"
    typography: "{typography.body}"
  button-ghost:
    backgroundColor: "{colors.glass-strong}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    height: "38px"
    typography: "{typography.body}"
  node-row:
    rounded: "{rounded.row}"
    height: "42px"
    padding: "0 12px"
    typography: "{typography.body}"
  import-sheet:
    backgroundColor: "{colors.sheet}"
    rounded: "{rounded.panel}"
    width: "364px"
---

# Design System: v2lite · 极简液态玻璃

## Overview

**窗口即开关。** 开关决定全局连接状态，用户无需配置协议、路由或端口。首次使用只要导入分享链接，日常使用只关注开关、当前节点和真实延迟。

## Layout

窗口 420×660，固定尺寸，透明标题栏，macOS 红绿灯位于 (20, 22)。顶部 60px 内居中组合 23px 折带 V 和 17px 半粗品牌字。状态始终跟在开关下面，距开关 22px。状态词行高 36px，说明行高 20px，间隔 6px。根据内容安排其余空间：

| 节点 | 开关顶部 | 状态下方 |
|---|---|---|
| 无 | 182px | 不画占位卡。间隔 42px 放主按钮「粘贴配置」，下方 14px 处显示支持的格式。点开关也可导入。 |
| 一个 | 144px | 只显示当前节点和延迟，避免列表重复同一项。 |
| 多个 | 88px | 当前节点与可滚动列表共享一块玻璃，细线分隔。 |

已有节点时，面板与状态间隔 24px。「粘贴配置」降为次按钮，距底 28px。两种按钮均为 208×46，左侧 18px 剪贴板图形。

## Colors & depth

窗口采用系统模糊和高明度底衬，降低壁纸对小字对比度的影响。底衬叠加两层浅色渐变（140° 昼光至暮紫，320° 海青至暖杏），开关后方的青蓝折光带随开关定位，正文区域留浅底。静止时不循环重绘。

面板用 64% 白玻璃、1px 亮边及 `glass::lift()` 的偏蓝软阴影。次按钮和输入框用 78% 白玻璃。模态面板用不透明的 `sheet`，避免上下两层文字重叠。只有旋钮使用单独的接触阴影。

`accent` 标记主操作、选中项及焦点。青绿、琥珀、暖红分别表示已连接、切换中、失败，状态同时用中文呈现。状态词、主延迟读数及导入标题用 700；品牌、当前节点名和按钮用 600；辅助信息用 400。系统字体为 macOS SF Pro Text、Windows Segoe UI Variable Text，其他平台回退 Inter。

## Components

### 开关

轨道 304×120，旋钮直径 100，边距 10，行程 184。圆顶玻璃透镜上是 38px 电源图形。渐变液面跟随旋钮，每 16ms 向目标移动剩余距离的 22%，误差小于 0.01 时停止。

| 状态 | 位置 | 交互 |
|---|---|---|
| 未连接 | 左 | 开启或首次导入 |
| 正在开启… | 中间 | 允许取消，首次引导系统授权 |
| 已保护 | 右 | 点击断开；换节点时重新连接 |
| 正在断开… | 回到左侧 | 等待后台确认，禁止重复请求 |
| 连接失败 | 左 | 提示原因与重试方式 |
| 断开失败 | 右 | 明确提示再次点击断开 |

### 节点

面板左右外距 28px。当前节点区高 88px、左右内距 20px；名称、地址截断，右侧读数不可被挤压。毫秒单位与大数字分级，低于 1ms 标为 `<1 ms`。首次等待显示「测速中…」，探测失败显示「无法连接」。

列表内距 8px，可见三行。行间距 2px；当前行用勾选、半粗名称、淡紫蓝底三重标记。上下键切换时跟滚。点击已选行不触发重连。

### 导入

面板居中，宽 364px，内距 20px、间距 14px。打开时聚焦 162px 高的多行输入区。长链接视觉折行，不修改原始行。重新导入前提示将替换已有节点，空白、纯注释或无效内容不覆盖旧配置。错误在输入框下方显示，关闭后不带回主窗口。

## Platform notes

macOS 菜单栏为 v2lite、连接、编辑、窗口、帮助。菜单与快捷键分发同一组操作。⌘K 切换、⌘I 打开导入、⌘V 粘贴、⌘Enter 确认，Windows 改用 Ctrl。Tab / Shift+Tab 切换焦点，Esc 取消导入。

macOS 状态栏另有 `NSStatusItem`（`tray.rs`，objc 直调 AppKit）：品牌 V 标 + 切换连接 / 节点单选 / 检查更新 / 打开 / 退出菜单。菜单动作经 channel 交给 gpui 任务串行处理（不轮询、不重入菜单跟踪）；菜单只在状态签名变化时重建，主窗口与菜单互相同步。自动更新（`update.rs`）参照 Kil 流程：读 `releases/latest.toml`（`version`/`sha256`/`url`）→ curl 下载 zip → SHA-256 + Developer ID 团队（`43VLF3KTFZ`）+ `spctl` 公证校验 → 就绪包暂存缓存目录，退出时原子换包并 `lsregister`；ad-hoc 或校验不符一律拒绝。

## 图形来源

- `scripts/draw-icon.rs` 原创折叠玻璃 V。`scripts/make-icon.sh` 离线生成 `resources/AppIcon-1024.png`、`AppIcon.icns`、`AppIcon.ico` 及无底座 `brand.png`。
- `scripts/make-glass.py` 用 NumPy 与 Pillow 绘制 `resources/tide.png`（2×）、`track.png`、`lens.png`（3×）。
- `resources/power.svg`、`check.svg`、`clipboard.svg` 为原生矢量路径。主窗口图形随程序嵌入，不依赖运行目录或网络。
