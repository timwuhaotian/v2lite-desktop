#!/usr/bin/env bash
# 下载 sing-box 正式版二进制到 resources/bin/
#   mac     -> resources/bin/sing-box      (darwin-arm64)
#   windows -> resources/bin/sing-box.exe  (windows-amd64)
#   all     -> 两个都下载
# 用法: scripts/get-sing-box.sh [--os mac|windows|all]
set -euo pipefail

OS="all"
while [ $# -gt 0 ]; do
  case "$1" in
    --os)
      OS="${2:-}"
      shift 2
      ;;
    -h|--help)
      echo "用法: $0 [--os mac|windows|all]"
      exit 0
      ;;
    *)
      echo "错误: 不认识的参数 $1" >&2
      echo "用法: $0 [--os mac|windows|all]" >&2
      exit 1
      ;;
  esac
done

case "$OS" in
  mac|windows|all) ;;
  *)
    echo "错误: --os 只能是 mac、windows 或 all，你给的是 \"$OS\"" >&2
    exit 1
    ;;
esac

REPO="SagerNet/sing-box"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="$ROOT_DIR/resources/bin"

say() { echo "[get-sing-box] $*"; }
die() { echo "[get-sing-box] 出错了: $*" >&2; exit 1; }

command -v curl >/dev/null 2>&1 || die "没找到 curl。请先安装 curl（macOS 自带，一般不会缺）。"

say "查询 $REPO 最新正式版 ..."
RELEASE_JSON="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest")" \
  || die "连不上 GitHub。请检查网络；如果在国内，可能需要开代理后再试。"

TAG="$(printf '%s' "$RELEASE_JSON" | sed -nE 's/.*"tag_name": *"([^"]+)".*/\1/p' | sed -n '1p')"
[ -n "$TAG" ] || die "解析 GitHub 返回的版本号失败，稍后再试。"
VERSION="${TAG#v}"
say "最新正式版: $VERSION"

mkdir -p "$OUT_DIR"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

download_mac() {
  local url="https://github.com/$REPO/releases/download/$TAG/sing-box-$VERSION-darwin-arm64.tar.gz"
  say "下载 macOS (arm64) 二进制 ..."
  curl -fL -o "$TMP_DIR/mac.tar.gz" "$url" \
    || die "下载 macOS 版失败（${url}）。请检查网络或稍后再试。"
  tar -xzf "$TMP_DIR/mac.tar.gz" -C "$TMP_DIR" \
    || die "解压 macOS 版压缩包失败。"
  local bin
  bin="$(find "$TMP_DIR" -type f -name sing-box -print -quit)"
  [ -n "$bin" ] || die "压缩包里没找到 sing-box 二进制，文件可能损坏，重试一次。"
  cp "$bin" "$OUT_DIR/sing-box"
  chmod +x "$OUT_DIR/sing-box"
  say "已保存: resources/bin/sing-box"
}

download_windows() {
  local url="https://github.com/$REPO/releases/download/$TAG/sing-box-$VERSION-windows-amd64.zip"
  say "下载 Windows (amd64) 二进制 ..."
  curl -fL -o "$TMP_DIR/win.zip" "$url" \
    || die "下载 Windows 版失败（${url}）。请检查网络或稍后再试。"
  unzip -oq "$TMP_DIR/win.zip" -d "$TMP_DIR/win" \
    || die "解压 Windows 版压缩包失败（需要 unzip 命令）。"
  local bin
  bin="$(find "$TMP_DIR/win" -type f -name sing-box.exe -print -quit)"
  [ -n "$bin" ] || die "压缩包里没找到 sing-box.exe，文件可能损坏，重试一次。"
  cp "$bin" "$OUT_DIR/sing-box.exe"
  say "已保存: resources/bin/sing-box.exe"
}

case "$OS" in
  mac) download_mac ;;
  windows) download_windows ;;
  all) download_mac; download_windows ;;
esac

say "完成。"
