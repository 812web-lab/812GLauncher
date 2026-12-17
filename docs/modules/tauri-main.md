# Оболочка Tauri: src-tauri/src/main.rs

`tauri.conf.json`: productName `812GLauncher`, identifier `com.812web.glauncher`, `frontendDist: ../ui`,
окно `main` 1160x740 (min 900x580), `withGlobalTauri: true`, `bundle.active: true` (AppImage и NSIS exe собираются в GitHub Actions).
`run.sh` → `cargo tauri dev` в `src-tauri`. Зависимости: `tauri 2`, `serde`, `serde_json`, `launcher-core` (path).

## Оверлей (плагин)

- При старте в `.setup` создаётся второе окно `overlay` (`WebviewUrl::App("overlay.html")`): без рамок, прозрачное,
  полноэкранное, always_on_top, не в панели задач, без фокуса. `set_ignore_cursor_events(true)` вызывается только
  после первого показа через 350 мс (на Linux до создания GdkWindow tao паникует). Углы и ориентация — через CSS
  внутри полноэкранного окна (на Wayland клиент не может сам позиционироваться).
- Видимость ведёт фоновый поток раз в 700 мс (`refresh_overlay_window`): окно показывается при
  `overlay.enabled && overlay.visible && (активная сессия playtime с ЖИВЫМ процессом игры или 8-секундный предпросмотр
  после горячей клавиши)`. `overlay_should_show` проверяет `playtime::process_alive(keyword)` у сессий и помнит
  `OVERLAY_SEEN_ALIVE`: как только процесс игры, который уже видели живым, исчез, оверлей скрывается в течение 0.7 с
  (не ждёт 15-секундного тика playtime). Короткая отстрочка 12 с действует только до первого появления процесса.
- Горячая клавиша **Shift+Num 8**: на Linux `register_kglobalaccel_hotkey()` через `gdbus` регистрирует в KDE
  KGlobalAccel действие `["812glauncher","toggle_overlay","812GLauncher","Показать или скрыть оверлей"]`, и
  ВСЕГДА вызывает `setShortcutKeys` с флагом `SetPresent = 2` (существующую клавишу сохраняет): без этого флага
  KGlobalAccel считает действие отсутствующим (`Component.isActive` = false) и не перехватывает реальное нажатие
  (хотя `invokeShortcut` срабатывает). Клавиша по умолчанию — Qt-код `570425400` (Shift+Num+8). Поток
  `spawn_overlay_hotkey_listener` читает сигнал `org.kde.kglobalaccel.Component.globalShortcutPressed` через
  `dbus-monitor` и вызывает `toggle_overlay_quick`; на выходе из приложения `dbus-monitor` гасится по PID, при
  старте подчищается осиротевший. Проверка: `Component.isActive` = true, `getGlobalShortcutsByKey(570425400)`
  показывает `toggle_overlay`. Без KDE — тихо ничего. В окне лаунчера дубль: JS слушает `Shift+Numpad8`.
- Слой поверх полноэкранных игр: KWin на Wayland не поддерживает always_on_top, а активное полноэкранное окно игры
  находится в слое Active (5), выше обычных/above-окон. Поэтому `ensure_kwin_overlay_layer_rule()` при старте добавляет в
  `~/.config/kwinrulesrc` правило `812GLauncher Overlay above fullscreen` (title exact, class 812glauncher,
  `layer=7`, `layerrule=2` — CriticalNotificationLayer, выше Active=5) и вызывает `org.kde.KWin.reconfigure`.
  Без правила оверлей виден только поверх обычных окон (лаунчера), но не поверх игры.
- Liquid Glass: `ensure_liquidglass_exclusion()` при наличии секции `[Effect-liquidglass]` в `kwinrc` добавляет
  класс `812glauncher` в `WindowClasses` (blacklist-режим `BlurNonMatching`) и перечитывает эффект через
  `org.kde.kwin.Effects.reconfigureEffect liquidglass`. Иначе прозрачное полноэкранное окно заставляло эффект
  размывать весь экран за оверлеем.
- MangoHud: `apply_mangohud_env` добавляет `MANGOHUD=1` и `MANGOHUD_CONFIG=output_folder=<data_dir>/mangohud,log_interval=100,autostart_log=1,alpha=0.0,background_alpha=0.0`
  (`alpha=0` скрывает собственный HUD MangoHud, чтобы не было чужого счётчика; лог FPS пишется; `no_display` в MangoHud 0.8.4
  ломает запись лога)
  в `execute` для `Action::Run` (legendary, proton run, прямой запуск) и в скрытый старт Steam (`steam -silent`).
  Если Steam уже запущен вручную, его игры переменные не получат (FPS будет «—»).

- Клики сквозь оверлей: после показа окну выставляется `set_ignore_cursor_events(true)` (пустая input-область
  Wayland/GDK), поэтому мышь и клавиатура попадают в игру, а не в оверлей.
- Закрытие лаунчера: `on_window_event` для окна `main` при `CloseRequested` закрывает окно `overlay` и вызывает
  `app.exit(0)`; `RunEvent::ExitRequested/Exit` убивает процесс `dbus-monitor`. Оверлей не остаётся висеть после
  закрытия лаунчера.

## Вспомогательные функции

- `load_config_and_refresh()` — `Config::load(config_path)`; если `epic_refresh_if_needed` обновил токен — сохраняет конфиг.
- `build_launcher()` — `Launcher::new(cfg, Arc::new(UreqClient))`.
- `run_action(kind, store, id, components, languages)` — общий путь установки/запуска:
  1. `bootstrap::preflight(store, pf_kind, cfg, &UreqClient)` (`launch_direct` проверяется как `launch`); есть фатальные ошибки → `Err("Не готово: ...")`.
  2. Действие: для `install` и `Store::Epic` + `components = Some(_)` → `epic_install_action(cfg, id, components, languages)`
     (выбор из UI); иначе `launcher.install(store, id)`; для `launch` — `launcher.launch(store, id)`;
     для `launch_direct` — `launcher.launch_direct(store, id)` (Battle.net: прямой запуск exe игры через `proton run`, остальные = launch).
  3. Если `install` + Epic и действие `Action::Run` — запускается `installs::spawn_install(store, id, title, program, args,
     config.downloads.speed_limit_mbps)` (прогресс в installs.json, лог, лимит скорости), `monitored = true`.
     Иначе `execute(&action)` (открыть URL или запустить процесс).
  4. Steam-запуск при `[steam] launch_silent` (по умолчанию вкл., только Linux): `ensure_steam_silent()` — если Steam не
     запущен (pid из `~/.steam/steam.pid`/`~/.local/share/Steam/steam.pid` не живой), запустить `steam -silent` из
     `/usr/sbin/steam` (или `/usr/bin/steam`, `/usr/games/steam`), ждать pid до 90 с и ещё 4 с, затем обычный путь
     `steam://run/<appid>` в работающем клиенте (окно Steam не появляется). Если Steam уже открыт — ничего не делает.
     Для Battle.net-запуска при `[battlenet] auto_close_after_game` оболочка запускает поток `spawn_battlenet_autoclose`:
     ждёт появления процесса игры в /proc, затем его выхода и закрывает Battle.net (`stop_battlenet`).
  5. Для `launch` и `launch_direct`: `playtime::session_start(key, keyword, now)` — старт самоучёта времени.
  6. Возвращает `ActionOutcome { action, executed, note }` (при фоновом подъёме Steam к note добавляется « (Steam поднят в фоне)»).
- `execute(action)` — `OpenUrl` → `open_url` (xdg-open / cmd), `Run` → `Command::new(program).args(...).spawn()`,
  `Manual` → открыть url или вернуть инструкции. `open_url` — платформенное открытие ссылки в браузере.
- `desktop_ua()` — UA десктопного Chrome для окна входа (иначе Steam отдаёт мобильную вёрстку).
- `open_login_window(app, title, url, dir_name)` — отдельное окно `web-login` (1000x820) с `data_directory =
  app_data_dir/<dir_name>` (свой профиль cookie: `steam-web`, `bnet-web`), внешний URL; закрывает старое окно.
- `read_cookies(app, dir_name, host)` — читает `<app_data>/<dir_name>/cookies` (Netscape) →
  `steam_store::cookie_header_from_netscape`.
- `wait_login_and_fetch(app, dir, host, ready, fetch, timeout)` — каждые 2 с проверяет cookie; когда `ready(header)` —
  вызывает `fetch(header)` (Rust-запрос с cookie); по успеху закрывает окно; таймаут 300 с (5 минут), закрытие окна
  пользователем → «окно входа закрыто».
- `wait_login_and_fetch` + `find_json_string(raw, key)` — грубый поиск строкового поля в JSON (battleTag/displayName).

## Tauri-команды (`invoke_handler`)

| Команда | Назначение |
|---|---|
| `get_config` | `Config::load(config_path)` для формы настроек |
| `save_config(config)` | Сохраняет настройки из UI; **секреты не затираются**: steam_id/steam_name/api_key, epic.legendary_bin/access_token/refresh_token/account_id/display_name/expires_epoch берутся из старого конфига (меняются только командами входа/выхода) |
| `statuses` | `Vec<ProviderStatus>` (async, spawn_blocking) |
| `library` | `LibraryReport` (async) |
| `proton_tools` | список `ProtonTool` для селекта в настройках |
| `steam_login` | Steam OpenID: `auth::steam_login` (открывает URL в браузере, локальный callback, проверка), ник `steam_persona`, сохраняет `steam_id/steam_name`; возвращает `LoginResult{display_name}` |
| `steam_logout` | очищает steam_id/steam_name |
| `steam_store_login(app)` | «ПОДТЯНУТЬ БИБЛИОТЕКУ STEAM»: нужен steam_id из OpenID; окно входа `https://store.steampowered.com/login/?redir=%2F` в профиле `steam-web`; ждёт cookie `steamLoginSecure` → `steam_store::fetch_owned_games` → `save_cache(steam_id, games)`; пустой список = ошибка «войдите в аккаунт, к которому относится SteamID»; возвращает `LoadResult{count, account}` |
| `epic_login_begin` | возвращает `epic_login_url()` и открывает его в браузере |
| `epic_login_finish(code)` | обмен `authorizationCode` → токены, `apply_epic_tokens`, сохраняет конфиг, `write_legendary_session` (user.json для legendary), возвращает имя |
| `epic_logout` | очищает токены Epic и удаляет `~/.config/legendary/user.json` |
| `open_link(url)` | открыть ссылку в браузере |
| `pick_folder(start?, title?)` | async: системный диалог выбора папки (Linux: zenity, иначе kdialog; Windows: FolderBrowserDialog через PowerShell; macOS: osascript). Возвращает путь или `null` при отмене; используется кнопкой «ОБЗОР…» для папки установки Epic |
| `profiles_list` / `profile_register(nickname)` / `profile_switch(id)` / `profile_logout` | локальные профили (profiles.rs) |
| `install_states` | `installs::all()` (опрос прогресса) |
| `game_requirements(store, id, title)` | async: кэш → Steam appdetails / Epic store-content / Battle.net пусто; кэширует; ошибка сети возвращается как Err (не кэшируется) |
| `epic_components(id)` | async: `components::refresh_options(&UreqClient, id)` → `EpicOptions{components, languages}` |
| `battlenet_login(app)` | окно входа `https://account.battle.net/` в профиле `bnet-web`; ждёт непустую cookie → Rust `GET https://account.battle.net/api/games-and-subs` с cookie → `parse_games_and_subs`; пусто → сохраняет сырой ответ в battlenet-web.json и ошибка; иначе сохраняет `WebCache{account, games, raw}` и `battlenet.account` в конфиг |
| `install_game(store, id, components?, languages?)` | async → `run_action("install", ...)` |
| `launch_game(store, id)` | async → `run_action("launch", ...)` |
| `launch_direct(store, id)` | async → `run_action("launch_direct", ...)`: для Battle.net прямой запуск exe игры через `proton run` выбранного Proton (без Battle.net и Steam), для остальных = launch |
| `battlenet_launcher_status()` | `{installed, exe, prefix, base, bnet_dir, proton}` — состояние лаунчера Battle.net в нашем префиксе (для блока в настройках) |
| `battlenet_install()` | async: проверяет Proton, вызывает `ensure_software_rendering` (конфиг), скачивает установщик Battle.net в `<база>/Battle.net/`, запускает его через `proton run` (`--lang=ruRU --installpath=C:\Program Files (x86)\Battle.net`, `WINEDLLOVERRIDES=locationapi=d`), возвращает `{installer, note}` |
| `battlenet_open()` | async: «ОТКРЫТЬ BATTLE.NET» — `launch_battlenet_action`: `Battle.net.exe --disable-gpu` через `proton run` (Experimental→стабильный Proton), `ensure_software_rendering`, возвращает `note` с именем Proton |
| `battlenet_stop()` | async: «ЗАКРЫТЬ BATTLE.NET» — `stop_battlenet` (`<proton>/files/bin/wineserver -k` с `WINEPREFIX=<pfx>`), закрывает зависшее окно и все процессы префикса |
| `install_pause(store, id)` / `install_resume(store, id)` / `install_cancel(store, id)` | async: `installs::pause/resume/cancel` по ключу `store:id` (SIGSTOP/SIGCONT/SIGTERM процессу legendary) |
| `verify_game(store, id)` | async, только Epic: `installs::spawn_task(..., "verify", legendary, ["verify", id])`, возвращает `{note}`; прогресс в install_states |
| `uninstall_game(store, id)` | async: Epic — `spawn_task(..., "uninstall", legendary, ["uninstall", "--skip-uninstaller", id])`; Steam — `steam://uninstall/<id>`; Battle.net — ошибка с подсказкой удалить через клиент Battle.net |
| `game_details(store, id)` | async: кэш `details-cache.json`; Steam — `details::steam_details` (appdetails + ProtonDB); для остальных пустой объект |
| `system_info()` | системная информация для окна «О моей системе» (`launcher_core::sysinfo::collect()`) |
| `copy_to_clipboard(text)` | копирует текст в системный буфер обмена: `wl-copy` / `xclip` / `xsel`, иначе KDE Klipper через `qdbus6`; ошибка если ничего не сработало |
| `disk_free(path?)` | свободное место на диске (байты) для папки (по умолчанию домашняя), `df -Pk` |
| `overlay_poll()` | async: `{config, metrics, accent}` — опрос окном оверлея (настройки + метрики + цвет акцента) |
| `overlay_metrics()` | async: метрики для живого предпросмотра в настройках |
| `overlay_toggle(app)` | переключает `[overlay] visible`, сохраняет конфиг, показывает предпросмотр на 8 с вне игры; возвращает новое visible |

## Фоновые потоки

`main()` запускает поток: каждые 15 секунд `playtime::tick_now()` (закрытие завершённых сессий и начисление минут).
Внутри `spawn_install` живут потоки чтения stdout/stderr, ожидания процесса и (на Unix) контроллер лимита скорости.

## Точки расширения

Новая команда: `#[tauri::command] async fn ...`, добавить в `generate_handler![...]`, в UI вызвать `invoke("имя", {...})`.
Ядро не импортирует Tauri — вся оркестрация здесь.

## Автообновление (команды оболочки)
- `app_version(app) -> String`: версия из `app.package_info().version`.
- `check_update(app) -> UpdateCheck`: `launcher_core::update::check_update` в `spawn_blocking` с текущей версией и `current_platform()`.
- `install_update(app) -> String`: проверка, скачивание в `data_dir/updates` (`download_asset`), на Linux проверка `APPIMAGE`,
  `write_linux_apply_script` + `/bin/sh`, на Windows запуск exe с `/S`, затем `app.exit(0)` через 1.5 с.
- `update_progress() -> UpdateProgress { active, percent, downloaded_mb, total_mb, message }` из статического `UPDATE_PROGRESS`.
- В `generate_handler!` добавлены `app_version`, `check_update`, `install_update`, `update_progress`.

## Окно запуска (splash)
- Главное окно `main` создаётся скрытым (`visible: false`), в `.setup` создаётся окно `splash` (`splash.html`, 460x240,
  без декораций, всегда сверху). `setup_splash` при ошибке создания показывает `main`.
- `startup_begin` запускает `startup_worker` в фоновом потоке; `startup_status` отдаёт `{phase, percent, downloaded_mb, total_mb, offline, message}`.
- `startup_worker` делает 5 попыток проверки обновлений с таймаутом 2.5 с и паузой 1.2 с: нет сети -> `phase=offline`,
  «НЕТ СЕТИ. ЗАПУСК В АВТОНОМНОМ РЕЖИМЕ», затем `finish_startup_ui` показывает `main` и закрывает `splash`;
  404 релизов -> «СКАНИРОВАНИЕ ЗАВЕРШЕНО»; новая версия -> скачивание с прогрессом 20..90%, установка 95%,
  затем `app.exit(0)` (Linux: скрипт ждёт PID и подменяет AppImage; Windows: `/S` установщик).
- `update_install_supported`: Linux только при наличии `APPIMAGE`, Windows только release-сборка (`!cfg!(debug_assertions)`).
