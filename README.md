# v2lite

极简 v2ray 客户端。macOS + Windows。一个开关，全局上网。

## 给用户（电脑小白）

- **一个巨型玻璃开关**：
  - 开 = 全局 TUN 上网，所有流量走代理。
  - 关 = 完全恢复，TUN 移除，系统回到原状。
- **首次使用**：把 v2rayN 的分享链接文本粘贴进来，即完成配置。
  - 支持 `vmess://` `vless://` `ss://` `trojan://`。
  - 导入一次，永久生效。
- **真延迟**：显示 TCPing 真实延迟（ms），看得懂"好不好用"。
- **没有高级配置**：没有路由规则、没有分流、没有协议参数。不学任何东西。
- **TUN 需要管理员授权**：
  - 点开关时系统弹一次密码框，输一次即可。
  - 一次会话只弹一次，之后开关随便拨。

## 操作与快捷键

macOS 菜单栏：v2lite、连接、编辑、窗口、帮助。Windows 请把下表的 ⌘ 换成 Ctrl。

- **屏幕右上角菜单栏图标**：显示与主窗口一致的品牌 V 标。点开可直接切换连接、在节点列表里切换默认节点（✓ 为当前默认，已连接时会自动重连）、检查更新、打开主窗口或退出。
- **自动更新**：后台定期检查新版本，下载后核对 SHA-256、Developer ID 团队签名与 Apple 公证，就绪后退出时自动安装。点「v2lite → 检查更新…」或菜单栏图标的「检查更新…」可立即检查；有就绪更新时会询问是否立即更新并重启。

| 快捷键 | 操作 |
| --- | --- |
| ⌘K | 切换连接，尚未配置时打开导入窗口 |
| ⌘I / ⌘V | 打开导入窗口 / 直接粘贴到导入窗口 |
| ⌘Enter / Esc | 确认导入（替换原有节点）/ 取消 |
| Tab / Shift+Tab | 移动焦点，列表内用 ↑ ↓ 切换节点 |
| F1 | 查看使用说明 |

## 给开发者

技术栈：Rust + gpui（vendored 0.2.2），代理内核 sing-box（外部进程托管）。

### 仓库结构

- `crates/v2lite-link` — 分享链接解析（vmess/vless/ss/trojan）。
- `crates/v2lite-runtime` — 隧道管理、提权、延迟探测、配置存储。
- `crates/v2lite` — gpui 主界面（唯一窗口 `src/app.rs`）。
- `vendor/gpui` — vendored gpui 0.2.2 模板（依赖，非 workspace 成员）。

### 构建

```sh
# 1. 取 sing-box 内核
scripts/get-sing-box.sh

# 2. 构建
cargo build --release

# 3. 打包
packaging/macos/build-app.sh      # macOS .app
packaging/windows/build.ps1       # Windows
```

### 配置文件位置

- macOS：`~/Library/Application Support/v2lite/`
- Windows：`%APPDATA%\v2lite\`

### 已知限制

- Windows 构建未在本机验证。
- sing-box 需自行下载（`scripts/get-sing-box.sh` 只是取件脚本）。
