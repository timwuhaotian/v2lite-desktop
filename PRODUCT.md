# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive（macOS + Windows 原生桌面；GPUI）

## Stack

Rust workspace + GPUI（参照 /Users/wuhaotian/code/kil 的技术栈：Rust 多 crate workspace、vendored gpui、deny unsafe、clippy pedantic）；代理内核 sing-box（外部进程托管）。

## Users

电脑小白：不懂协议、端口、路由规则，只想"打开就能翻墙，关掉就恢复"。一次粘贴配置，之后只碰一个开关。

## Product Purpose

极简 v2ray 客户端：一个开关控制全局 TUN 代理。开启即全局上网（含 TUN，系统级接管全部流量），关闭即完全退出。让用户以最低认知成本获得可用的科学上网。

## Positioning

v2rayN 的极简反面：没有服务器列表编辑、没有路由规则、没有协议参数面板。一个开关 + 一次文本导入 + 真延迟显示，其余全部内置默认。

## Operating Context

- 首次使用：粘贴一段配置文本（v2rayN 分享链接 vmess:// vless:// ss:// trojan://，多行可多个节点）即完成配置。
- 日常使用：只看主界面的开关与当前节点延迟。
- TUN 需要管理员/提权授权；授权体验对小白必须有明确引导。
- macOS 与 Windows 行为一致。

## Capabilities and Constraints

- 默认全局模式：所有流量经代理；TUN 模式开启即系统全局接管。关闭 = 进程停止、TUN 移除、系统恢复原状。
- 文本导入配置（分享链接）；节点以真实延迟（TCPing/对服务器地址探测）展示并自动选优或手动点选。
- 真 PING：对节点服务器地址做真实连接延迟测试，显示 ms。
- 无高级配置：无路由规则、无分流、无协议参数编辑、无日志面板（出错给一句人话提示）。
- 内核：sing-box（已确认），TUN 全局由其承载。
- 未定：订阅 URL 自动更新、开机自启、托盘菜单范围、系统代理模式（非 TUN）备选。

## Brand Commitments

名称 v2lite。视觉方向：极简液态玻璃（用户指定，绑定）。

## Evidence on Hand

参考产品 https://github.com/2dust/v2rayN（仅取其"文本导入 + 真延迟"心智，不取其复杂度）。无现成素材、截图、文案。

## Product Principles

1. 一个开关即产品：开=全局上网，关=一切复原，没有第三种状态需要理解。
2. 一切技术细节内部消化：协议、端口、TUN、路由全部内置，界面永不暴露。
3. 出错说人话：任何失败只给一句可执行的中文提示，不给日志。
4. 导入一次即永久：粘贴文本后不再需要配置动作。
5. 延迟是唯一的健康信号：真实 ms 数字让用户自己看得懂"好不好用"。
