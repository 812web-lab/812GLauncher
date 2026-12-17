#!/usr/bin/env bash
# 812GLauncher: запуск в режиме разработки (Tauri dev, без сборки установщиков).
# Использование: ./run.sh [доп. аргументы cargo tauri dev]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

say()  { printf '%s\n' "$*"; }
fail() { printf 'ОШИБКА: %s\n' "$*" >&2; exit 1; }

command -v cargo >/dev/null 2>&1 || fail "не найден cargo. Установите Rust: https://rustup.rs"

# Системная библиотека webview, без неё Tauri не соберётся на Linux.
if [[ "$(uname -s)" == "Linux" ]] && ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  fail "не найден пакет webkit2gtk-4.1 (нужен для окна Tauri).
  Arch:   sudo pacman -S --needed webkit2gtk-4.1 base-devel curl
  Ubuntu: sudo apt install libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev"
fi

if ! cargo tauri --version >/dev/null 2>&1; then
  fail "не найден tauri-cli. Установите: cargo install tauri-cli --version '^2' --locked"
fi

cd "$ROOT/src-tauri"
say "Запуск 812GLauncher (режим разработки)..."
exec cargo tauri dev "$@"
