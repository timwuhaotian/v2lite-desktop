# Windows 打包

## 前置

1. 安装 Rust（rustup）。
2. 下载 sing-box 内核（在 macOS/Linux 或 Git Bash 里跑）：

   ```sh
   scripts/get-sing-box.sh --os windows   # 生成 resources/bin/sing-box.exe
   ```

## 构建

在 PowerShell 里：

```powershell
powershell -ExecutionPolicy Bypass -File packaging\windows\build.ps1
```

## 产物

- `dist\v2lite.exe` — 主程序
- `dist\sing-box.exe` — v2ray 内核（必须和 v2lite.exe 放同一目录）

把这两个文件拷到任意目录即可运行。
