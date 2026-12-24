# 构建 Windows 版 v2lite
# 用法: powershell -ExecutionPolicy Bypass -File packaging\windows\build.ps1
# 产物: dist\v2lite.exe + dist\sing-box.exe
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)

Write-Host "[build] cargo build --release ..."
Push-Location $Root
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Pop-Location
    Write-Error "cargo 构建失败，请先修好编译错误。"
    exit 1
}
Pop-Location

$Exe = Join-Path $Root "target\release\v2lite.exe"
if (!(Test-Path $Exe)) {
    Write-Error "找不到 $Exe"
    exit 1
}

$SingBox = Join-Path $Root "resources\bin\sing-box.exe"
if (!(Test-Path $SingBox)) {
    Write-Error "找不到 sing-box.exe: $SingBox`n请先运行 scripts\get-sing-box.sh --os windows 下载内核。"
    exit 1
}

$Dist = Join-Path $Root "dist"
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
Copy-Item $Exe (Join-Path $Dist "v2lite.exe") -Force
Copy-Item $SingBox (Join-Path $Dist "sing-box.exe") -Force

Write-Host "[build] 完成: dist\v2lite.exe + dist\sing-box.exe"
