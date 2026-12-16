#!/usr/bin/env bash
# 构建行情的 macOS 版，用稳定的代码签名身份打包，装到 ~/Applications/Market.app 并启动。
#
#   ./scripts/install-macos.command
#   MAC_APP_SIGN="Apple Development: ..." ./scripts/install-macos.command
#   MAC_APP_SIGN=- ./scripts/install-macos.command   临时签名（重装后会再次弹钥匙串密码）
#
# 不指定身份时自动取钥匙串里第一张可用的 Apple Development / Developer ID Application
# 证书。固定签名让钥匙串的“始终允许”在重装后继续有效；读取 Cloudflare R2 凭证时由
# Touch ID（系统密码兜底）授权，不再要求登录钥匙串密码。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

APP_NAME="Market"
BUNDLE_ID="com.xduncle.market"
APP="$HOME/Applications/$APP_NAME.app"

say() { printf '\n\033[1;36m==> %s\033[0m\n' "$*"; }
die() { printf '\n\033[1;31m错误：%s\033[0m\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || die "install-macos.command 只能在 macOS 上运行。"
command -v cargo >/dev/null 2>&1 || die "没找到 cargo。先装 Rust：https://rustup.rs"
[ -f "$ROOT/Cargo.toml" ] || die "脚本的上一级目录不是 market 项目根目录。"
[ -d "$ROOT/../rune" ] || die "缺少同级目录 ../rune（Rune 框架）。"

# ---- 选签名身份 ------------------------------------------------------------

SIGN="${MAC_APP_SIGN:-}"
if [ -z "$SIGN" ]; then
    SIGN="$(security find-identity -v -p codesigning 2>/dev/null \
        | awk -F'"' '/"(Apple Development|Developer ID Application|Mac Developer):/ { print $2; exit }' || true)"
fi
[ -n "$SIGN" ] || die "没有找到可用的代码签名证书。请设置 MAC_APP_SIGN，或显式用 MAC_APP_SIGN=- 临时签名。"
if [ "$SIGN" = "-" ]; then
    say "使用临时签名（重装后会再次弹钥匙串密码）"
else
    say "签名身份：$SIGN"
fi

# ---- 从 master 图标生成 .icns ----------------------------------------------

TMP="$(mktemp -d "${TMPDIR:-/tmp}/market-install.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
ICONSET="$TMP/Market.iconset"
mkdir -p "$ICONSET"
cp assets/app-icon/app-icon-16.png   "$ICONSET/icon_16x16.png"
cp assets/app-icon/app-icon-32.png   "$ICONSET/icon_16x16@2x.png"
cp assets/app-icon/app-icon-32.png   "$ICONSET/icon_32x32.png"
cp assets/app-icon/app-icon-64.png   "$ICONSET/icon_32x32@2x.png"
cp assets/app-icon/app-icon-128.png  "$ICONSET/icon_128x128.png"
cp assets/app-icon/app-icon-256.png  "$ICONSET/icon_128x128@2x.png"
cp assets/app-icon/app-icon-256.png  "$ICONSET/icon_256x256.png"
cp assets/app-icon/app-icon-512.png  "$ICONSET/icon_256x256@2x.png"
cp assets/app-icon/app-icon-512.png  "$ICONSET/icon_512x512.png"
cp assets/app-icon/app-icon-1024.png "$ICONSET/icon_512x512@2x.png"
ICNS="$TMP/Market.icns"
iconutil -c icns "$ICONSET" -o "$ICNS" >/dev/null

# ---- 构建 ------------------------------------------------------------------

say "编译 release 版"
cargo build --release --offline -p market

# ---- 关闭旧版本，装新版本，再打开 ------------------------------------------
# 新版启动时会弹 Touch ID 授权，等待它会让 mac-app 的 15 秒 ready 检查超时；
# 所以用 --only-relaunch 只安装不等待启动，随后由这里打开应用。

if pgrep -f "$APP/Contents/MacOS/market" >/dev/null 2>&1; then
    say "关闭正在运行的 $APP_NAME"
    osascript -e "tell application id \"$BUNDLE_ID\" to quit" >/dev/null 2>&1 || true
    for _ in $(seq 1 50); do
        pgrep -f "$APP/Contents/MacOS/market" >/dev/null 2>&1 || break
        sleep 0.2
    done
    pgrep -f "$APP/Contents/MacOS/market" >/dev/null 2>&1 \
        && die "$APP_NAME 没有退出，请手动关闭后重试。"
fi

say "安装到 $APP"
MAC_APP_SIGN="$SIGN" "$ROOT/../rune/scripts/mac-app" \
    --name "$APP_NAME" --id "$BUNDLE_ID" --exe market \
    --icon "$ICNS" --bin "$ROOT/target/release/market" \
    --no-rune-ready --only-relaunch

open -n "$APP"
say "已启动 $APP_NAME"
