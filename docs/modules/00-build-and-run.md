# Сборка, запуск, зависимости

## Стек

- **Tauri 2** (2.13.1) оболочка: `src-tauri/`, плагинов Tauri нет, только std-команды и `WebviewWindowBuilder` для окон входа.
- **Rust-ядро**: отдельный крейт `launcher-core` в `crates/core` (без зависимостей от Tauri/UI).
- **UI**: `ui/index.html`, `ui/app.js`, `ui/styles.css`, без сборщика; в Tauri грузятся локально, в браузере работают в демо-режиме (`mockInvoke`).
- Воркспейс: корневой `Cargo.toml` (workspace `crates/core`), `src-tauri/Cargo.toml` зависит от `launcher-core` по пути.

## Запуск (Linux)

```bash
cd /home/mym812/812WEB/812GLauncher
./run.sh
```

`run.sh`: проверяет `cargo`, `pkg-config webkit2gtk-4.1`, `tauri-cli`, затем `exec cargo tauri dev`.
Системные пакеты (Arch): `webkit2gtk-4.1`, `tauri-cli`. Ошибки `Gdk-CRITICAL ... GDK_IS_WAYLAND_WINDOW` — безвредные предупреждения.

Остановка: `pkill -x 812glauncher`. Правило Мирослава: после своих проверок Карен закрывает всё, что запускала
(лаунчер, `cargo-tauri`, тестовые `legendary`). `pkill -f "legendary install"` не использовать: шаблон совпадает с
командной строкой самого шелла и убивает его. Проверять через `ps -eo pid,args | grep bin/legendary`.

## Движок установки Epic (legendary)

Скачивается автоматически при первой установке Epic-игры (`bootstrap::ensure_legendary`) в `~/.config/812glauncher/bin/legendary`
(релиз 0.21.1, ~3.1 МБ, chmod +x). В конфиге можно указать свой путь `epic.legendary_bin`.
Файлы legendary и его сессия: `~/.config/legendary/` (`user.json`, `installed.json`, `config.ini`, `metadata/`, `manifests/`).
Игры Epic ставятся в `~/Games/<app_name>/`. Battle.net (наш префикс под Proton) — в `<папка установки игр>/Battle.net/`.

## Сборка и тесты

```bash
cargo test -p launcher-core              # 78 тестов ядра
cargo build -p launcher-core             # ядро
cargo build -p launcher-core --bin glctl # CLI-утилита: target/debug/glctl
cd src-tauri && cargo build              # оболочка Tauri: src-tauri/target/debug/812glauncher
node --check ui/app.js                   # синтаксис UI после правок JS
```

Быстрая проверка окна: `./run.sh` в фоне (`setsid nohup ./run.sh > /tmp/gl-run.log 2>&1 < /dev/null &`), скриншот
`spectacle -b -f -n -o file.png` (окно справа; раньше кадрировали `(2280,100)-(3580,1120)` при 3840 ширины).

## Переменные окружения

- `812GLAUNCHER_HOME` — переопределяет папку данных (используется тестами и для портативности).
- `STEAM_ROOT` — дополнительный корень Steam для автопоиска.

## Демо-режим UI (без Tauri)

Открыть в браузере `ui/index.html` (в Browser Use: `goto_url("file:///home/mym812/812WEB/812GLauncher/ui/index.html?r=N")`,
`?r=N` меняет фиктивный кэш браузера). При отсутствии `window.__TAURI_INTERNALS__` `invoke()` идёт в `mockInvoke`:
демо-библиотека, демо-конфиг, демо-установка Fortnite, демо-требования, демо-компоненты/языки. Реальные данные не трогаются.
