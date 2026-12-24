---
version: 1
slug: "crates-v2lite-src-app-rs"
primary_target: "crates/v2lite/src/app.rs"
related_targets: []
---

# Surface: 主窗口（唯一界面）

Scope: the app's single window (`crates/v2lite/src/app.rs`), all states. Visitor mode: Operate.
Audience: 电脑小白。Job: 打开开关就全局上网，关掉就复原。Task: 看懂状态、一键开关、粘贴配置、认出延迟。Proof/content: 真实节点与真 PING ms。Constraints: 无高级配置；TUN 提权一次；macOS + Windows 同一界面。
Chosen direction: 极简液态玻璃（用户 pin）。Memorable moment: 巨型玻璃开关被"点亮"的瞬间——液态光注入玻璃，整窗玻璃随之微微泛光，延迟数字活起来。
Unresolved: 托盘/开机自启范围；订阅 URL；非 TUN 系统代理备选。

## Direction contract

THESIS: The whole product is one physical glass switch whose on/off state equals the system's state; it refuses the VPN-client default of a server dashboard with panels of settings. The window is not a control panel with a toggle inside — the window is the toggle.

OWN-WORLD: Liquid glass: frosted translucent panels with a 1px inner light edge (bright top, shadowed bottom), floating over a soft ambient field of slow-moving pastel color (dusk violet, sea teal, warm apricot) that shows through every glass surface. High-radius rounded glass (24–32px), layered depth via translucency not heavy shadow. System type stacks (SF Pro / Segoe UI Variable), generous padding, one spacing rhythm. State color does real work: connected = living teal-green glow, connecting = amber pulse, off = quiet neutral glass, error = one warm red line.

STORY: The user opens the app and sees one enormous glass switch and one number. They flip the switch; light fills the glass and the number comes alive. Config arrives once by pasting text. Nothing else is ever learned, needed, or exposed.

FIRST VIEWPORT: One 420×600 borderless rounded glass window. Top: small mark + status word (已保护 / 未连接). Upper-middle at hero scale: the giant glass pill toggle (~300×120), the largest object on screen. Directly beneath: current node as a glass capsule with real ping ms (tabular) and its server address. Below: the compact node list (name, ms), tap to switch. Bottom: one quiet glass button 粘贴配置 + one-line hint. Signature move lives in the toggle: pouring liquid light.

FORM: `seed: none (pinned)`. User's words: "极简液态玻璃风格" and "默认打开就是全局模式包括TUN（socket），关闭就是关闭，支持文本导入配置即可，支持真PING，无需v2rayn里的高级配置".

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance.
