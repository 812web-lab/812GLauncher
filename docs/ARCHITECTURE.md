# Архитектура 812GLauncher

Документ верхнего уровня. По каждому модулю отдельная страница в [modules/](modules/README.md).
Журнал работ и текущее состояние — в [STATUS.md](STATUS.md).

## Принципы

1. **Всё есть плагин.** Ядро (`crates/core`) — набор независимых модулей с узкими интерфейсами:
   - магазины: трейт `Provider` (`providers/{steam,epic,battlenet}.rs`), выключенный в конфиге плагин не создаётся;
   - сеть: трейт `HttpClient` (в продакшене `UreqClient`, в тестах моки);
   - команды: трейт `CommandRunner` (в продакшене `SystemCommandRunner`).
   Правки одного модуля не ломают другие: общие типы только в `model.rs`/`config.rs`.
2. **Ядро ничего не исполняет.** Провайдеры возвращают `Action::{OpenUrl, Run, Manual}`; исполняет оболочка Tauri.
   Поэтому ядро тестируется без GUI и без запуска процессов.
3. **Оболочка тонкая.** `src-tauri/src/main.rs`: команды `invoke`, окна входа WebKit с отдельными профилями cookie,
   чтение cookie, исполнение `Action`, запуск фоновых потоков (прогресс установок, учёт времени).
4. **UI без сборщика.** `ui/`: HTML/CSS/JS, в браузере работает в демо-режиме (`mockInvoke`) для проверки вёрстки.
5. **Пользователь не видит чужих лаунчеров.** Вход — в окне/браузере по OAuth/OpenID; установка Epic — через legendary
   (автоматически скачивается), Steam — через `steam://`. Battle.net не требует Steam: ставится кнопкой в настройках в
   свой Wine-префикс под Proton, игры ставятся/обновляются нашим Battle.net (`Battle.net.exe --disable-gpu --exec=launch <код>`),
   а играть можно вообще без Battle.net (прямой запуск exe игры через `proton run`). Без установленного Battle.net — откат на `battlenet://`.

## Слои и потоки

```
┌──────────────────────────── ui/ (HTML/CSS/JS) ────────────────────────────┐
│ экраны: НАСТРОЙКИ · БИБЛИОТЕКА (список + карточка) · ПРОФИЛЬ              │
│ модалка установки (компоненты + языки), тосты, опрос прогресса (1.2 с)     │
└───────────────▲ invoke(cmd, args) ───────────────────────┬────────────────┘
                │                                           │
┌───────────────┴──────────── src-tauri/src/main.rs ───────▼────────────────┐
│ get_config/save_config · statuses · library · proton_tools                 │
│ steam_login · steam_store_login · epic_login_begin/finish · battlenet_login│
│ profiles_* · install_states · game_requirements · epic_components          │
│ install_game(store,id,components?,languages?) · launch_game · launch_direct│
│ battlenet_launcher_status · battlenet_install · battlenet_open/stop        │
│ run_action(install|launch|launch_direct): preflight → Action →              │
│   spawn_install (Epic) | execute                                           │
│ фоновые потоки: чтение stdout/stderr legendary, лимит скорости, playtime   │
│ окна входа web-login: профили cookie steam-web / bnet-web                  │
└───────────────▲──────────────────────────────────────────┬────────────────┘
                │ Launcher { config, providers }           │
┌───────────────┴──────────────── crates/core ──────────────▼────────────────┐
│ registry::Launcher → providers::{Steam, Epic, Battlenet}                  │
│ auth (Steam OpenID, Epic OAuth, API Epic, legendary session)              │
│ bootstrap (preflight, ensure_legendary) · proton::discover/resolve_wine    │
│ battlenet_launcher (свой префикс, proton run, --disable-gpu, прямой запуск)│
│ installs (прогресс legendary, лог, лимит скорости)                         │
│ components (SDL: компоненты/языки → --install-tag) · requirements          │
│ steam_store (protobuf GetOwnedGames, cookie Netscape)                      │
│ playtime (самоучёт) · profiles · paths · config · net · vdf · protobuf     │
└────────────────────────────────────────────────────────────────────────────┘
        │ legendary (процесс, ~/.config/812glauncher/bin/legendary)
        │ proton run (Battle.net в ~/Games/Battle.net/pfx) · steam:// · battlenet:// (откат)
        ▼
   ~/.config/legendary, ~/Games/<app_name>, Steam-библиотеки, ~/Games/Battle.net, Battle.net product.db
```

## Ключевые сценарии

### Вход в магазин

- **Steam OpenID**: `steam_login` → `auth::steam_login` поднимает локальный callback, открывает браузер, валидирует
  ответ у Steam (`check_authentication`), сохраняет `steam_id`; ник — `steam_persona`.
  Купленные игры: кнопка «ПОДТЯНУТЬ БИБЛИОТЕКУ STEAM» → окно `store.steampowered.com` в профиле `steam-web` (десктопный UA) →
  ждём cookie `steamLoginSecure` в Netscape-файле WebKit → Rust-запрос `Player/GetOwnedGames` (protobuf, varint steamid) с cookie →
  `steam-store-owned.json`. Ключи Web API не используются.
- **Epic OAuth**: «ВОЙТИ ЧЕРЕЗ EPIC» открывает URL `epicgames.com/id/api/redirect?...&responseType=code`, пользователь вставляет
  `authorizationCode` → `epic_exchange_code` → токены в `config.toml` → `write_legendary_session` пишет `~/.config/legendary/user.json`
  (чтобы legendary работал без своего входа). Истёкший токен обновляется в `load_config_and_refresh`.
- **Battle.net**: окно `account.battle.net` в профиле `bnet-web`; после входа Rust запрашивает
  `account.battle.net/api/games-and-subs` с cookie → `battlenet-web.json` + `battlenet.account`.

### Библиотека

`Launcher::library()` опрашивает включённые провайдеры; ошибка магазина уходит в `errors`, не ломая остальные.
Сортировка: установленные первыми, затем по названию. В `extra["playtime_tracked_minutes"]` добавляется самоучтённое время.
Steam объединяет купленные игры (`steam-store-owned.json`) с локальным сканом (`appmanifest_*.acf`) и временем из
`localconfig.vdf`; Epic — ассеты API + названия из кэша/пакетных запросов + установленные из `installed.json`;
Battle.net — `battlenet-web.json` + `product.db`. Служебные программы Steam (Proton, рантаймы) отфильтрованы.

### Установка

1. UI: `install_game(store, id, components?, languages?)`. Для Epic с SDL UI заранее получает `epic_components(id)`
   (`EpicOptions { components, languages }`) и показывает модалку; пользователь выбирает опциональные компоненты и языки.
2. `run_action`: `bootstrap::preflight` (Epic: вход, legendary — при отсутствии скачивается, Proton; Steam: клиент;
   Battle.net: клиент) → при фатальной ошибке «Не готово: ...».
3. Действие:
   - Epic: `epic_install_action` → `Action::Run { legendary, install --yes [--skip-sdl | --install-tag "" ...] <app> }`;
     оболочка запускает `installs::spawn_install` (stdin=/dev/null, stdout/stderr в пайпы, лог в `install-logs/`,
     состояние в `installs.json`, опциональный лимит скорости через `kill -STOP/-CONT`). UI опрашивает `install_states`.
   - Steam: `Action::OpenUrl { steam://install/<appid> }` (ставит клиент Steam).
   - Battle.net: если наш Battle.net установлен — `Battle.net.exe --disable-gpu --exec=launch <код>` через `proton run`
     (`battlenet_launcher.rs`); иначе откат `Action::OpenUrl { battlenet://<product_code> }`.
4. Прогресс (Epic) парсится из строк legendary (`Install size`, `= Progress: … ETA`, `- Downloaded`, `+ Download`, `+ Disk`).

### Запуск

`launch_game` / `launch_direct` → preflight → `Action`. Для Steam-запуска при `[steam] launch_silent` (по умолчанию вкл.,
Linux) оболочка сначала поднимает Steam скрыто (`ensure_steam_silent`: `steam -silent` + ожидание `steam.pid` + 4 с) и только затем
открывает `steam://run/<appid>`, поэтому окно Steam не всплывает; если Steam уже запущен, окно остаётся как есть. Далее:: Steam `steam://run/<appid>`; Epic `legendary launch <app> [--wine <proton-wine>]`;
Battle.net: «через Battle.net» — `Battle.net.exe --disable-gpu --exec=launch <код>` через `proton run` (откат `battlenet://<код>`);
«без Battle.net» (`launch_direct`) — прямой запуск exe игры (`Wow.exe` из `_retail_`/`_forever_`/`_classic_`) через `proton run`
в префиксе игры, без Battle.net и Steam. После запуска оболочка открывает сессию самоучёта
(`playtime::session_start`), фоновый поток раз в 15 с закрывает сессии и начисляет минуты.

### Карточка игры

`renderGamePage` показывает метаданные, системные требования (ленивая команда `game_requirements`, кэш
`requirements-cache.json`: Steam appdetails; Epic store-content по slug из названия; Battle.net — нет данных) и
состояние установки (прогресс, вес, скачано, скорость загрузки/записи, ETA, лимит).

## Решения и почему так

- **Tauri 2, UI на чистом JS** — лёгкость, запуск из исходников без сборки установщиков, минимум зависимостей.
- **Ядро отдельным крейтом** — тестируемость (78 тестов с моками сети/команд) и переносимость на Windows.
- **Steam без Web API-ключа** — внутренний protobuf-эндпоинт магазина + cookie из окна входа (как в Hydra Launcher).
- **Epic через legendary** — открытый CLI с OAuth; движок скачивается сам (bootstrap), сессия пишется из нашего OAuth.
- **Battle.net без API и без Steam** — веб-сессия аккаунта (`games-and-subs`) + `product.db`; Battle.net ставится в
  `<база>/Battle.net/pfx` и запускается скриптом `proton run` (не голым wine: иначе 32-битный `Agent.exe` не стартует,
  ошибка BLZBNTBTS0000005C). Интерфейс Battle.net (CEF) на KDE Wayland + NVIDIA с аппаратным рендером чёрный, поэтому
  `--disable-gpu` + `Client.HardwareAcceleration=false` в `Battle.net.config` (`ensure_software_rendering`). Закрытие —
  `wineserver -k` по префиксу. Прямой запуск exe игр — `launch_direct`.
- **SDL (компоненты/языки)**: данные с `api.legendary.gl/v1/sdl/<key>.json` (как в legendary), кэш на диске + офлайн-копия;
  выбор передаётся `--install-tag` (повторяемый, `""` = база/английский), что отключает интерактивный `sdl_prompt` legendary.
- **Лимит скорости** — у legendary своего нет; прижимаем среднюю скорость паузами процесса (`SIGSTOP/SIGCONT`), только Unix.
- **Самоучёт времени** — для магазинов без времени в игре; Steam-время берётся из API и `localconfig.vdf` (минуты).
- **Профили локальные** — регистрация через Telegram OAuth зарезервирована (поле `telegram_id`), пока ника нет.

## Файлы данных (кратко; подробно — modules/data-files.md)

`~/.config/812glauncher/`: `config.toml`, `bin/legendary`, `installs.json`, `install-logs/`, `requirements-cache.json`,
`sdl-<key>.json`, `steam-store-owned.json`, `epic-catalog-cache.json`, `battlenet-web.json`, `playtime.json`, `profiles.json`.
`~/Games/Battle.net/`: `Battle.net-Setup.exe`, `pfx/` (Wine-префикс: `drive_c/Program Files (x86)/Battle.net`, `Battle.net.exe`,
`ProgramData/Battle.net/Agent/{product.db,Logs}`, `users/steamuser/AppData/{Roaming,Local}/Battle.net`).
`~/.local/share/com.812web.glauncher/`: профили cookie `steam-web/`, `bnet-web/`.
`~/.config/legendary/`: `user.json` (пишем мы), `installed.json`, `config.ini`, кэши legendary. Игры Epic — `~/Games/<app_name>`.

## Безопасность

- Пароли магазинов в лаунчер не вводятся и не хранятся; вход — OAuth/OpenID в браузере или окне WebKit (пароль идёт напрямую магазину).
- Токены Epic и SteamID лежат в `config.toml` в домашней папке; `save_config` из UI не затирает секреты (только команды входа/выхода).
- Cookie магазинов — в профилях WebKit (`steam-web/`, `bnet-web/`) в `app_data_dir`.
- Никаких внешних картинок и шрифтов: UI полностью локальный.

## Границы и ограничения

- Windows: код платформенный (пути, открытие ссылок, legendary.exe), но живьём проверялся только Linux (Arch, KDE Wayland).
- Лимит скорости загрузки — только Unix.
- Battle.net: прямой загрузчик NGDP/TACT не реализован; игры ставятся/обновляются через клиент Battle.net (наш, `--exec=launch`),
  играть можно напрямую exe (`launch_direct`). UI Battle.net работает в программном рендере (медленнее, но стабильно).
  Автозапуск Battle.net после установки может открыться без флага — конфиг с `HardwareAcceleration=false` это закрывает.
- Epic-требования: slug строится из названия, часть игр (нестандартные slug) данных не получит.
- Epic-языки: только Fortnite (теги `Lang*` в SDL); у Cyberpunk языки — это отдельные компоненты-паки.
- Telegram-вход в профили не реализован.
