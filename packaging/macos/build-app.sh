#!/usr/bin/env bash
# 组装 macOS 应用: dist/v2lite.app
#   Contents/MacOS/v2lite            主程序 (cargo build --release)
#   Contents/Resources/bin/sing-box  内核二进制 (先跑 scripts/get-sing-box.sh)
#   Contents/Info.plist
# 用法: packaging/macos/build-app.sh [--skip-build] [--binary <路径>]
#   --skip-build   跳过 cargo build（已构建过时用）
#   --binary PATH  用指定二进制代替 target/release/v2lite（测试用）
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$ROOT_DIR/dist/v2lite.app"
SKIP_BUILD=0
BINARY=""

while [ $# -gt 0 ]; do
  case "$1" in
    --skip-build) SKIP_BUILD=1; shift ;;
    --binary) BINARY="${2:-}"; shift 2 ;;
    -h|--help)
      echo "用法: $0 [--skip-build] [--binary <路径>]"
      exit 0
      ;;
    *)
      echo "错误: 不认识的参数 $1" >&2
      exit 1
      ;;
  esac
done

say() { echo "[build-app] $*"; }
die() { echo "[build-app] 出错了: $*" >&2; exit 1; }

if [ "$SKIP_BUILD" -eq 0 ] && [ -z "$BINARY" ]; then
  say "cargo build --release ..."
  (cd "$ROOT_DIR" && cargo build --release) || die "cargo 构建失败，请先修好编译错误。"
fi

if [ -z "$BINARY" ]; then
  BINARY="$ROOT_DIR/target/release/v2lite"
fi
[ -f "$BINARY" ] || die "找不到主程序二进制: ${BINARY}。先 cargo build --release，或用 --binary 指定。"

SING_BOX="$ROOT_DIR/resources/bin/sing-box"
[ -f "$SING_BOX" ] || die "找不到 sing-box: ${SING_BOX}。先跑 scripts/get-sing-box.sh 下载内核。"

say "组装 $APP_DIR ..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources/bin"

cp "$ROOT_DIR/packaging/macos/Info.plist" "$APP_DIR/Contents/Info.plist"
cp "$BINARY" "$APP_DIR/Contents/MacOS/v2lite"
cp "$SING_BOX" "$APP_DIR/Contents/Resources/bin/sing-box"
chmod +x "$APP_DIR/Contents/MacOS/v2lite" "$APP_DIR/Contents/Resources/bin/sing-box"

ICON="$ROOT_DIR/resources/AppIcon.icns"
if [ -f "$ICON" ]; then
  cp "$ICON" "$APP_DIR/Contents/Resources/AppIcon.icns"
else
  say "提示: 没找到 resources/AppIcon.icns，跳过图标（不影响运行）。"
fi

say "完成: dist/v2lite.app"
