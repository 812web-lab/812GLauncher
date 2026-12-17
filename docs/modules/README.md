# 812GLauncher: документация по модулям

Проект: **812GLauncher** — лёгкий пиксельный двуцветный Steam-like игровой лаунчер (Tauri 2 + Rust-ядро + HTML/CSS/JS).
Объединяет библиотеки Steam, Epic Games и Battle.net, даёт вход через OAuth, установку и запуск игр.

Принцип: **«всё есть плагин»**: ядро (`crates/core`) не знает про UI и не запускает процессы;
магазины — плагины за трейтом `Provider`; оболочка (`src-tauri`) тонкая (команды + окна входа);
интерфейс (`ui/`) — чистые HTML/CSS/JS без сборщика.

Общие документы: `README.md` (корень), `docs/ARCHITECTURE.md`, `docs/PROVIDERS.md`, `docs/STATUS.md` (журнал работ и текущее состояние).

## Карта модулей

| Документ | Что описывает | Файлы |
|---|---|---|
| [00-build-and-run.md](00-build-and-run.md) | Сборка, запуск, зависимости, тесты, отладка | `run.sh`, `Cargo.toml`, `src-tauri/Cargo.toml`, `tauri.conf.json` |
| [core-lib-error-model.md](core-lib-error-model.md) | Корень ядра, ошибки, общие модели данных | `crates/core/src/lib.rs`, `error.rs`, `model.rs` |
| [core-paths-config.md](core-paths-config.md) | Пути данных, поиск Steam/Battle.net, конфиг TOML | `paths.rs`, `config.rs` |
| [core-net-vdf-protobuf.md](core-net-vdf-protobuf.md) | HTTP-клиент, запуск команд, VDF-парсер, мини-protobuf | `net.rs`, `vdf.rs`, `protobuf.rs` |
| [core-auth.md](core-auth.md) | Steam OpenID, Epic OAuth, API Epic, сессия legendary | `auth.rs` |
| [core-steam-store-provider.md](core-steam-store-provider.md) | Библиотека Steam (купленные + локальные), время в игре | `steam_store.rs`, `providers/steam.rs` |
| [core-epic-provider.md](core-epic-provider.md) | Плагин Epic Games через API Epic + legendary | `providers/epic.rs` |
| [core-battlenet-provider.md](core-battlenet-provider.md) | Плагин Battle.net (веб-сессия, product.db, WoW-режимы, подписка) | `providers/battlenet.rs` |
| [core-battlenet-launcher.md](core-battlenet-launcher.md) | Battle.net без Steam: установка в свой префикс под Proton, прямой запуск игр | `battlenet_launcher.rs` |
| [core-proton.md](core-proton.md) | Поиск Proton в Steam, выбор wine для Epic и скрипта proton для Battle.net | `proton.rs` |
| [core-bootstrap-registry.md](core-bootstrap-registry.md) | Preflight-проверки, движок legendary, реестр плагинов | `bootstrap.rs`, `registry.rs`, `providers/mod.rs` |
| [core-installs.md](core-installs.md) | Прогресс legendary, лог, лимит скорости, пауза/отмена, verify/uninstall-задачи | `installs.rs` |
| [core-components.md](core-components.md) | Selective downloads Epic: компоненты и языки | `components.rs` |
| [core-requirements.md](core-requirements.md) | Системные требования из Steam/Epic | `requirements.rs` |
| [core-details.md](core-details.md) | Детали игры (описание, дата выхода, жанры) и оценка ProtonDB | `details.rs` |
| [overlay.md](overlay.md) | Внутриигровой оверлей: метрики FPS/CPU/RAM/GPU/VRAM, конфиг `[overlay]` | `overlay.rs` |
| [core-sysinfo.md](core-sysinfo.md) | Системная информация для окна «О моей системе»: ОС, железо, память, GPU | `sysinfo.rs` |
| [core-playtime-profiles.md](core-playtime-profiles.md) | Самоучёт игрового времени, профили | `playtime.rs`, `profiles.rs` |
| [glctl.md](glctl.md) | Консольная утилита ядра (отладка без GUI) | `crates/core/src/bin/glctl.rs` |
| [tauri-main.md](tauri-main.md) | Оболочка Tauri: команды, окна входа, оркестрация | `src-tauri/src/main.rs` |
| [ui.md](ui.md) | Интерфейс: экраны, состояние, демо-режим, модалки (установка, о системе, о лаунчере) | `ui/index.html`, `ui/app.js`, `ui/styles.css` |
| [data-files.md](data-files.md) | Все файлы на диске: что где лежит и кто пишет | `~/.config/812glauncher`, `~/.config/legendary`, `~/Games` |
| [testing.md](testing.md) | Как проверять: тесты ядра, демо-UI, живые проверки | — |
- [core-update.md](core-update.md): автообновление (манифест latest.json, скачивание, SHA-256, скрипт подмены AppImage).
