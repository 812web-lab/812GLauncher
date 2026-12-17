# 812GLauncher: состояние и журнал работ

## Актуальное состояние на 15.12.2026 (после всей серии правок)

Документация актуализирована по факту кода (`cargo test -p launcher-core`: **78 тестов**, `cargo build` оболочки и
`node --check ui/app.js` проходят). Ниже журнал по итерациям, от старых к новым; описание модулей — в
[docs/modules/](modules/README.md).

**Сейчас реализовано и проверено:**
- Библиотека: Steam (OpenID + внутренний API магазина по cookie, локальные `appmanifest`/`localconfig`), Epic (OAuth +
  legendary, кэш каталога), Battle.net (веб-сессия `games-and-subs`, `product.db`, режимы WoW `WoW`/`WoWF`/`WoWC`, подписка).
- Установка Epic через legendary: выбор компонентов и языков SDL (`--install-tag`, `--skip-sdl`), карточка установки
  (вес, скачано, скорость загрузки/записи, ETA), лог `install-logs/`, лимит скорости `SIGSTOP/SIGCONT` (`[downloads] speed_limit_mbps`),
  папка установки игр `[downloads] install_dir` (кнопка «ОБЗОР…»).
- Системные требования в карточке: Steam appdetails, Epic store-content (Battle.net данных не отдаёт), кэш.
- Оформление: акцентный цвет `[ui] accent` (свотчи + hex, живое превью), фон `#0A0F0A`.
- Battle.net без Steam (`battlenet_launcher.rs`, `docs/modules/core-battlenet-launcher.md`):
  - кнопка «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET» в настройках: официальный установщик качается в
    `<downloads.install_dir | ~/Games>/Battle.net/`, ставится в отдельный префикс `Battle.net/pfx` скриптом `proton run`
    (голый wine не поднимает 32-битный Agent.exe → BLZBNTBTS0000005C); `--lang=ruRU --installpath=C:\Program Files (x86)\Battle.net`;
  - `pick_battlenet_proton`: при выбранном `Proton - Experimental` для Battle.net берётся стабильный Proton с наибольшей
    версией (`Proton 11.0`); подтверждено, что `--in-process-gpu` окно входа НЕ лечит;
  - окно входа Battle.net на KDE Wayland + NVIDIA чёрное с аппаратным рендером CEF; лечится `Battle.net.exe --disable-gpu`
    и `Client.HardwareAcceleration="false"` в `Battle.net.config` (`ensure_software_rendering`, пишется и перед установщиком);
    проверено скриншотами для обоих Proton;
  - в настройках кнопки «ОТКРЫТЬ BATTLE.NET» (`battlenet_open`) и «ЗАКРЫТЬ BATTLE.NET» (`battlenet_stop`, `wineserver -k`);
    статус опрашивается до 10 минут, снимается при появлении лаунчера, обновляется по фокусу окна;
  - карточки Battle.net-игр: «ИГРАТЬ БЕЗ BATTLE.NET» (`launch_direct`: прямой exe через `proton run`, экономия ~5-6 ГБ RAM) и
    «ИГРАТЬ ЧЕРЕЗ BATTLE.NET» (`Battle.net.exe --disable-gpu --exec=launch <код>`); у не установленной — «УСТАНОВИТЬ» + «ИГРАТЬ ЧЕРЕЗ BATTLE.NET»;
  - `BattlenetProvider::db_path` сначала смотрит `product.db` в нашем префиксе; `glctl bnet-status`, `glctl launch-direct`.
- Живьём подтверждено (15.12.2026): установка Battle.net из лаунчера, окно входа Battle.net с логином рисуется
  (`--disable-gpu` + `HardwareAcceleration=false`), окно закрывается по X и кнопкой «ЗАКРЫТЬ BATTLE.NET».

- Steam-игры без окна Steam (15.12.2026, после просьбы Мирослава): в настройках STEAM чекбокс «НЕ ОТКРЫВАТЬ ОКНО STEAM ПРИ
  ЗАПУСКЕ ИГР» (`[steam] launch_silent`, по умолчанию вкл., Linux). Оболочка (`ensure_steam_silent`) при запуске Steam-игры,
  если клиент не запущен, поднимает его скрыто (`steam -silent`), ждёт `steam.pid` + 4 с и затем открывает `steam://run/<appid>`;
  если Steam уже открыт — ничего не меняет. Проверено вживую: `steam -silent` + `steam steam://run/1324780` (Easy Red 2) →
  окно Steam не появляется, открывается только окно игры (тестовый запуск закрыт `steam -shutdown`). Одной командой
  `steam -silent steam://run/...` пользоваться нельзя: окно Steam открывается. Вариант обхода самого Steam (прямой exe)
  обсуждён и отклонён: Steam нужен.

- UI-правки 15.12.2026 (5 пунктов): (1) в статус-баре справа «812WEB» (`.statusbar-brand`); (2) настройки разбиты на вкладки
  «МАГАЗИНЫ И АВТОРИЗАЦИЯ» / «СОВМЕСТИМОСТЬ И ЗАГРУЗКИ» / «ВНЕШНИЙ ВИД» (`#settingsTabs`, `data-cat` у секций, `applySettingsTab`);
  (3) два счётчика времени в карточке: «ВРЕМЯ В ИГРЕ (МАГАЗИН)» (`extra.playtime_minutes`, для Epic/Battle.net «НЕ ОТДАЁТСЯ») и
  «ЧЕРЕЗ ЛАУНЧЕР» (`extra.playtime_tracked_minutes`); (4) у Battle.net-игр приоритетная кнопка теперь «ИГРАТЬ ЧЕРЕЗ BATTLE.NET»
  (`btn-play`, `launch`), «ИГРАТЬ БЕЗ BATTLE.NET» — вторичная; (5) кнопка-глазик `.eye-btn[data-open-store]` в правом верхнем
  углу карточки открывает страницу игры в браузере (`storePageUrl`: Steam по appid, Epic поиск, Battle.net сайт серии по коду).
  Проверено в демо-UI (скриншоты), `node --check ui/app.js` OK; тесты ядра 56.
- UI 15.12.2026: главное меню — «⚙ НАСТРОЙКИ / ▦ БИБЛИОТЕКА / ● ПРОФИЛЬ» (все `.nav-item` в одном стиле); справа вверху —
  кнопка-кнопка «ОБНОВИТЬ БИБЛИОТЕКУ» (`#refreshBtn`, `btn btn-small`) и справа от неё `syncInfo` (дата и время последнего
  обновления).

- Пакет улучшений 15.12.2026 (пункты 1, 2, 3, 5 из предложенного списка):
  - установки Epic: пауза/продолжить (`SIGSTOP/SIGCONT`), отмена (`SIGTERM`, состояние `cancelled`), «ПРОВЕРИТЬ ФАЙЛЫ»
    (`legendary verify`, kind=verify), «УДАЛИТЬ» (`legendary uninstall --skip-uninstaller`; Steam `steam://uninstall/<id>`;
    Battle.net — через клиент), свободное место на диске (`disk_free`, `df -Pk`), PID legendary и paused/kind в installs.json;
    команды `install_pause/resume/cancel`, `verify_game`, `uninstall_game`; тест `cancel_marks_task_cancelled_and_kills_process`. Тестов 58.
  - карточка игры: детали Steam (описание, дата выхода, разработчик, издатель, жанры) + оценка ProtonDB (модуль `details.rs`,
    кэш `details-cache.json`, команда `game_details`), предупреждение «ТРЕБУЕТ ОБНОВЛЕНИЯ В STEAM» (`StateFlags` appmanifest,
    `extra.update_required`).
  - библиотека: сортировка (`#sortSel`: default/name/playtime/size/recent), избранное (звёздочка `.fav-btn`, чип «ИЗБРАННОЕ»,
    localStorage `812gl-favorites`), `extra.last_played` из playtime.json для сортировки «НЕДАВНИЕ», статистика профиля
    (время из магазина / через лаунчер / избранное); опция `[battlenet] auto_close_after_game` (закрывать Battle.net после выхода
    из игры, поток в оболочке). В настройках: свободное место в ЗАГРУЗКАХ, заметки «БИБЛИОТЕКА ОБНОВЛЕНА» в магазинах.

- Косметика и исправления 15.12.2026:
  - все выпадающие списки (`#sortSel`, `#proton_tool`) — собственный пиксельный компонент `enhanceSelect` (`.pselect`:
    кнопка `.pselect-btn` + меню `.pselect-menu`/`.pselect-opt`) вместо нативного GTK-меню WebKitGTK; закрытие по клику
    вне и Escape; значения по-прежнему в скрытых `<select>`.
  - чипы сегмента переключателя состояний (`.segmented`) снова с полными рамками 2px и зазором 4px: раньше правая рамка
    снималась у всех, кроме последнего, и после переноса «ИЗБРАННОЕ» на вторую строку «ДОСТУПНО» оставалось без стеночки.
  - нативный GTK-поп-ап также мог перехватывать ввод на KDE Wayland и мешать закрытию окна крестиком; после замены на
    `.pselect` закрытие проверено владельцем (работает).

- Внутриигровой оверлей 15.12.2026 (плагин, отдельный модуль):
  - ядро `overlay.rs`: CPU (/proc/stat), RAM (/proc/meminfo), GPU/VRAM (nvidia-smi, кэш 900 мс; sysfs AMD), FPS из лога
    MangoHud (`data_dir/mangohud`, самые свежие `.csv`), `OverlayConfig` + `normalized()`, тесты (всего 73).
- FPS-трекер для Windows 15.12.2026:
  - встроен PresentMon v2.6.1 (`src-tauri/resources/bin/PresentMon.exe`, 980 КБ, лицензия `resources/presentmon/LICENSE`,
    ресурс Tauri `bin/PresentMon.exe`); `bundled::install_bundled_presentmon` копирует его в `data_dir/bin/PresentMon.exe`.
  - оболочка (`presentmon` в `main.rs`) запускает PresentMon при старте игры из лаунчера (kind launch/launch_direct) с
    `--output_stdout --no_console_stats --session_name 812GLauncher --stop_existing_session`, читает CSV из stdout,
    парсит `Application`/`MsBetweenPresents` (ядро: `parse_presentmon_header`, `parse_presentmon_row`) и складывает FPS в
    `WIN_FPS`; `collect()` на Windows берёт FPS процесса активного окна (`GetForegroundWindow` → `QueryFullProcessImageNameW`,
    свежесть < 2 с). На выходе из лаунчера PresentMon завершается.
  - тест `parses_presentmon_header_and_row` (кавычки в имени приложения, 60/120 FPS, NA), всего 73 теста.
  - ограничение: PresentMon использует ETW; без прав на сессию (зависит от политики Windows) FPS будет «—»; реальный
    запуск на Windows 11 ещё не проверялся, компиляция под x86_64-pc-windows-gnu проходит.
- Оверлей на Windows 15.12.2026:
  - `overlay.rs`: загрузка CPU через `GetSystemTimes` (kernel32), ОЗУ через `GlobalMemoryStatusEx`, GPU/VRAM/температура
    через `nvidia-smi` (с `CREATE_NO_WINDOW`) и запасной путь через PowerShell: LibreHardwareMonitor/OpenHardwareMonitor
    WMI (`root/LibreHardwareMonitor`, `root/OpenHardwareMonitor`) и `MSAcpi_ThermalZoneTemperature`; датчики кэшируются
    на 5 секунд. `GpuReading` переведён на вариант с необязательными полями, чтобы температура могла быть без загрузки/VRAM.
    AMD GPU на Windows без LibreHardwareMonitor может остаться без метрик (универсального API температуры нет).
  - Глобальная горячая клавиша Shift+Num 8 на Windows: `win_hotkey` в `src-tauri/src/main.rs` регистрирует
    `RegisterHotKey(MOD_SHIFT|MOD_NOREPEAT, VK_NUMPAD8)` в отдельном потоке с `GetMessageW` и переключает оверлей через
    `run_on_main_thread`. KDE-ветка (KGlobalAccel/dbus-monitor) остаётся только для Linux.
  - `playtime::process_alive` на Windows запускает `tasklist` с `CREATE_NO_WINDOW`, чтобы консоль не мигала на каждом тике.
  - Ограничения Windows-версии: FPS реализован через встроенный PresentMon (см. запись выше);
    температура CPU/AMD GPU зависит от доступности WMI-датчиков (LibreHardwareMonitor или ACPI thermal zone); сборка и
    проверка на реальной Windows 11 ещё не выполнялись.
- Температуры в оверлее 15.12.2026:
  - `OverlayMetrics` получил `cpu_temp_c` и `gpu_temp_c`; `OverlayConfig` — флаги `cpu_temp` / `gpu_temp`, порядок
    `fps, cpu, cpu_temp, ram, gpu, gpu_temp, vram` (старые конфиги без новых ключей дополняются `normalized()`).
  - CPU temp: `/sys/class/hwmon`, СРЕДНЕЕ по ядрам (`coretemp` Core N; Package id 0 не берём, он показывал 61 вместо 51
    у системного монитора; без ядерных меток — среднее Tctl/Tdie),
    запасной путь `/sys/class/thermal` (`x86_pkg_temp`, `TCPU`); GPU temp: `nvidia-smi temperature.gpu` или AMD sysfs
    `hwmon/temp1_input`. Живая проверка `glctl overlay` после перехода на среднее: `cpu_temp_c: 54.0`, `gpu_temp_c: 48.4`.
  - UI: подписи «ТЕМП ЦП» и «ТЕМП ГП» в оверлее, настройках (чекбоксы и стрелки порядка), превью; в «О лаунчере» и
    подсказке обновлено описание. Тесты `parses_nvidia_temperature`, `cpu_temp_averages_cores_and_falls_back_to_sensors`,
    всего 71.
- Универсальная версия для Arch Linux и Windows 11 (15.12.2026):
  - `[battlenet] use_proton` (bool): по умолчанию `true` на Linux/Unix и `false` на Windows; старые конфиги без поля
    получают платформенное значение по умолчанию. На Linux при выключенном переключателе установка/запуск Battle.net
    возвращают понятную ошибку (`proton_disabled_error`), а не падают в `battlenet://`; на Windows Battle.net и игры
    работают нативно (`find_launcher_exe`, `installer_run_action`, `launch_*` уже имеют Windows-ветки).
  - UI: в разделе BATTLE.NET чекбокс `#battlenet_use_proton` «ИСПОЛЬЗОВАТЬ PROTON-СОВМЕСТИМОСТЬ ДЛЯ BATTLE.NET» с
    пояснением, что на Linux он включает Proton, а на Windows всё работает нативно; чекбокс и все Linux-настройки
    видны на обеих системах, интерфейс один и тот же. В «О лаунчере» добавлена вкладка «Одна версия для Arch Linux и
    Windows 11?» (10 вопросов).
  - Встроенные ресурсы: `src-tauri/resources/bin/legendary-linux-x64` (3 МБ) и `legendary-windows-x64.exe` (17 МБ),
    `src-tauri/resources/mangohud/{x86_64,x86}/libMangoHud.so` + LICENSE. `bundled.rs` при старте копирует legendary в
    `data_dir/bin` (bootstrap теперь сначала берёт его и только потом PATH), а MangoHud раскладывает в
    `data_dir/mangohud/lib` и при отсутствии системного MangoHud создаёт пользовательский Vulkan implicit layer
    (`~/.local/share/vulkan/implicit_layer.d/812GLauncher-MangoHud.*.json`). Тесты `gl-bundled`, `gl-mh-manifest`,
    `proton_compat_toggle_off_blocks_battlenet_on_linux`, всего 69.
  - `tauri.conf.json` подготовлен под будущую упаковку (resources, иконки, `windows.webviewInstallMode=offlineInstaller`,
    AppImage), но `bundle.active` сейчас `false`: по просьбе владельца сборка приложения отложена, продолжаем работу с
    самим лаунчером. Собранный при тесте AppImage удалён.
  - оболочка: второе окно `overlay` (transparent, fullscreen, always_on_top, skip_taskbar, click-through через 350 мс после
    показа), видимость по ЖИВОМУ процессу игры (проверка каждые 700 мс, после выхода из игры окно скрывается меньше чем за
    секунду; короткая отстрочка 12 с только до первого появления процесса) или по 8-секундному предпросмотру; при закрытии
    главного окна лаунчера оверлей закрывается и приложение выходит. Команды `overlay_poll`, `overlay_metrics`,
    `overlay_toggle`; горячая клавиша Shift+Num 8 через KDE KGlobalAccel (D-Bus `doRegister`/`setShortcutKeys` с флагом
    `SetPresent=2`, код 570425400, прослушивание `globalShortcutPressed` через `dbus-monitor`) + дубль Shift+Numpad8 в окне
    лаунчера. Проверено: `Component.isActive=true`, `getGlobalShortcutsByKey(570425400)` возвращает `toggle_overlay`.
  - слой поверх полноэкранных игр: правило KWin в `~/.config/kwinrulesrc` (`title=812GLauncher Overlay`, `layer=7`,
    `layerrule=2`, CriticalNotificationLayer выше Active=5), создаётся функцией `ensure_kwin_overlay_layer_rule()` при старте
    и перечитывается через `org.kde.KWin.reconfigure`; без него Wayland always_on_top не поднимал оверлей над игрой.
  - MangoHud установлен (`mangohud` + `lib32-mangohud` 0.8.4-1); переменные `MANGOHUD=1` и `MANGOHUD_CONFIG` с
    `output_folder=<data_dir>/mangohud,log_interval=100,autostart_log=1,alpha=0.0,background_alpha=0.0` выставляются при запуске игр (Action::Run и
    `steam -silent`). `alpha=0` скрывает собственный HUD MangoHud (чужой счётчик в игре), лог FPS продолжает писаться.
    Проверено на vkcube: FPS в оверлее = 60, HUD MangoHud не отображается.
  - Liquid Glass (эффект пользователя): прозрачное полноэкранное окно вызывало размытие всего экрана; добавлено исключение
    класса `812glauncher` в `[Effect-liquidglass] WindowClasses` (kwinrc) с перечитыванием эффекта через
    `org.kde.kwin.Effects.reconfigureEffect liquidglass`; в приложении `ensure_liquidglass_exclusion()` делает это при старте.
    Проверено: фон за плашками чёткий.
  - настройки UI: вкладка ОВЕРЛЕЙ (плагин/показ, 4 угла, ориентация, чекбоксы и порядок счётчиков стрелками, живой
    предпросмотр); окно `overlay.html/css/js`.
  - Исправления по итогам живого запуска WoW (15.12.2026):
    - оверлей не показывался поверх полноэкранной игры: на Wayland always_on_top не работает, игра в слое Active (5), а окно
      оверлея было в Normal (2). Добавлено правило KWin `~/.config/kwinrulesrc` (`title=812GLauncher Overlay`, `layer=7`,
      `layerrule=2` — CriticalNotificationLayer) и функция `ensure_kwin_overlay_layer_rule()` (создаёт правило и вызывает
      `org.kde.KWin.reconfigure`). Проверено на полноэкранном vkcube: оверлей layer=7, виден поверх игры.
    - «чужой счётчик» в игре — собственный HUD MangoHud (мы включали MANGOHUD=1 для лога FPS). В `MANGOHUD_CONFIG` добавлен
      `no_display`: HUD скрыт. Но в MangoHud 0.8.4 `no_display` отключает и запись лога (исправлено в MangoHud 28.10.2026,
      issue #1782): в итоге FPS в оверлее пропал. Заменено на `alpha=0.0,background_alpha=0.0` без `no_display`: HUD
      невидим, logging остаётся активным (тест `mangohud_config_hides_hud_and_keeps_logging`, всего 66 тестов).
      Подтверждено владельцем 15.12.2026: после перезапуска лаунчера (и Battle.net) и запуска WoW из лаунчера FPS
      отображается, собственный HUD MangoHud в игре не виден.
    - тест `cancel_marks_task_cancelled_and_kills_process` больше не флакает: `installs::cancel` сохраняет state=cancelled до
      отправки SIGTERM, ожидатель не успевает перезаписать его на error.
- Исправление удаления Epic-игр 15.12.2026: `uninstall_game` для Epic вызывал `legendary uninstall --skip-uninstaller <id>`
  без `--yes`. У legendary есть интерактивное подтверждение (`Do you wish to uninstall ...?`), а stdin у фоновой задачи
  `/dev/null`, поэтому установка падала с `EOFError: EOF when reading a line` (код 1). Теперь вызывается
  `legendary uninstall --yes --skip-uninstaller <id>`. После перезапуска лаунчера кнопка «УДАЛИТЬ» у Fortnite и других
  Epic-игр работает без подтверждения.
- Доработки окон «О системе» и Proton 15.12.2026:
  - строка «Данные собраны локально...» выровнена по левому краю с текстом таблицы: `.sys-note` получила `padding: 9px 10px`
    и нижнюю рамку вместо внешнего отступа;
  - в окне «О МОЕЙ СИСТЕМЕ» добавлена кнопка «СКОПИРОВАТЬ» (`#sysCopyBtn`): формирует текстовый блок системы
    (`systemInfoText`), копирует через Tauri-команду `copy_to_clipboard` (wl-copy / xclip / xsel, запасной путь KDE
    Klipper `qdbus6 org.kde.klipper /klipper setClipboardContents`; проверено: Klipper принимает и отдаёт текст), затем
    navigator.clipboard и textarea+execCommand; кнопка показывает «СКОПИРОВАНО» и тост;
  - ко всем упоминаниям Proton в интерфейсе добавлена пометка «ТОЛЬКО ДЛЯ LINUX» и пояснение, что на Windows игры
    запускаются нативно и Proton не нужен: бейдж `.only-linux` в заголовках PROTON и лаунчера Battle.net, подписи
    чекбокса и списка сборок, подсказки в настройках Epic/Battle.net/Proton и вкладки «О лаунчере» (запуск, магазины,
    Proton, плагины).
- Кнопки «О МОЕЙ СИСТЕМЕ» и «О ЛАУНЧЕРЕ» в правом нижнем углу 15.12.2026:
  - ядро: новый модуль `sysinfo.rs` (`SystemInfo`: ОС из `/etc/os-release`, ядро, графическая среда, имя компьютера,
    модель и число потоков CPU, занято/всего ОЗУ, видеокарта и VRAM через nvidia-smi или sysfs AMD; 4 теста, всего 65).
  - Tauri: команда `system_info()`; CLI: `glctl sysinfo`. Реальный вывод на машине: Arch Linux, ядро 7.3.5-arch1-1,
    KDE Plasma 6 (Wayland), `13th Gen Intel(R) Core(TM) i7-13650HX` (20 потоков), 15684 МБ ОЗУ, NVIDIA GeForce RTX 4060
    Laptop GPU (8188 МБ VRAM).
  - UI: в статус-баре справа две кнопки `.status-link`; модалка «О МОЕЙ СИСТЕМЕ» (`#sysModal`, таблица характеристик,
    кнопки ОБНОВИТЬ/ЗАКРЫТЬ, закрытие по Esc и клику по фону) и модалка «О ЛАУНЧЕРЕ» (`#aboutModal`): вертикальные вкладки
    слева (9 вопросов, один вопрос = одна вкладка), ответ справа; активная вкладка инвертирована. Проверено в браузерном
    демо: обе модалки открываются, 9 вкладок переключаются, данные выводятся. `node --check ui/app.js` OK.
- Исправления оверлея 15.12.2026 (2), подтверждено владельцем: в игре всё работает (оверлей виден, Shift+Num 8 переключает, после выхода из игры и закрытия лаунчера не висит):
    - Shift+Num 8 не работал в игре: `setShortcutKeys` вызывался с флагами 0, из-за чего KGlobalAccel не помечал действие
      присутствующим (`Component.isActive=false`) и не регистрировал реальный захват клавиши (`invokeShortcut` при этом
      работал). Теперь всегда вызывается с флагом `SetPresent=2` (существующая раскладка/клавиша сохраняется); проверено:
      `isActive=true`, `getGlobalShortcutsByKey(570425400)` возвращает наш `toggle_overlay`.
    - оверлей висел после закрытия игры: видимость теперь проверяет живой процесс игры (`playtime::process_alive` + память
      `OVERLAY_SEEN_ALIVE`) каждые 700 мс; после исчезновения процесса, который уже был жив, окно скрывается меньше чем за
      секунду (проверено: зелёные плашки в правом верхнем углу исчезли за 1.2 с после kill тестового процесса).
    - оверлей висел после закрытия лаунчера: `on_window_event` на `CloseRequested` окна main закрывает окно overlay и делает
      `app.exit(0)`, `RunEvent::Exit...` убивает `dbus-monitor` (плюс подчистка осиротевшего при старте).
    - клики сквозь оверлей: `set_ignore_cursor_events(true)` после показа (пустая input-область), ввод идёт в игру.
  - ограничения: FPS для Steam-игр работает, только если Steam поднят нашим лаунчером в фоне (у уже запущенного Steam
    переменные MangoHud не появятся); на Windows метрики CPU/RAM пока не собираются (оверлей кроссплатформенный по окну,
    но датчики — Linux).

**Не реализовано / ограничения:** установка игр Battle.net только через клиент Battle.net (NGDP/TACT-загрузчика нет);
UI Battle.net работает в программном рендере; Windows-ветка платформенная, живьём не проверялась; лимит скорости — только Unix;
вход в профили через Telegram не реализован; языки Epic — только Fortnite.


## Исправлено 15.12.2026: разбор Battle.net games-and-subs (тост «список игр не распознан»)

- [x] Причина: реальный ответ `account.battle.net/api/games-and-subs` имеет формат `{"gameAccounts":[...]}` с полями
  `titleId`, `localizedGameName`, `gameAccountName`, `regionalGameFranchiseIconFilename`, `displayOrder` и т.д.,
  а старый `parse_games_and_subs` искал только `name`/`productCode`.
- [x] Исправлено в `providers/battlenet.rs`: разбор `gameAccounts` (сортировка по displayOrder, чистка ®/™ и дубля
  префикса, код продукта по значку франшизы/названию: world-of-warcraft.svg→WoW, hearthstone.svg→WTCG,
  overwatch*→Pro, diablo-iv→Fen, diablo-iii→D3 и т.д., дедупликация кодов: WoW retail/classic = одна игра WoW).
  Старый гибкий парсер оставлен как фолбэк.
- [x] `load_web_cache()` авто-починил уже сохранённый `battlenet-web.json` (raw → games) без повторного входа:
  Hearthstone (WTCG) и World of Warcraft: Midnight (WoW), статус «Аккаунт Battle.net подключён. Куплено игр: 2»,
  действия `battlenet://WoW` / `battlenet://WTCG` проверены через glctl. Тестов ядра: 49.

## Добавлено 15.12.2026: Battle.net — режимы WoW и подписка

- [x] Один WoW-аккаунт раскладывается на три карточки: World of Warcraft: Midnight (`WoW`),
  World of Warcraft: Forever (`WoWF`), World of Warcraft Classic (`WoWC`); запуск `battlenet://WoWF` / `battlenet://WoWC` /
  `battlenet://WoW` (через клиент Battle.net). Раньше показывался только один WoW.
- [x] Имя аккаунта из `account.battle.net/api/user` (battleTag: у владельца `GodDan#21131`) и подписки из
  `account.battle.net/api/subs`; статус: «Аккаунт Battle.net подключён: GodDan#21131. Игр в аккаунте: 4.
  Подписка: World of Warcraft: Subscription - 1 Month неактивна (истекла 2026-06-25)».
  Важно: WoW: Forever и WoW Classic работают по подписке WoW/Game Time; у владельца подписка истекла 25.06.2026,
  после продления статус сам обновится при «ОБНОВИТЬ» (refresh_battlenet_web, троттлинг 5 с, без повторного входа).
- [x] `battlenet_login` дополнительно запрашивает `/api/user` и `/api/subs` с той же cookie; `load_web_cache()`
  перепаривает `raw` актуальным парсером и обновляет старый кэш. Текущий кэш владельца и `battlenet.account` в
  `config.toml` уже заполнены: 4 игры Battle.net (Hearthstone, WoW Classic, WoW: Forever, WoW: Midnight).
- [x] Ограничение честное: аккаунтный API Blizzard НЕ отдаёт список купленных/лицензионных игр (D4, OW2, SC2, WC3...):
  в `games-and-subs` только игровые аккаунты (WoW, Hearthstone), в истории покупок — только Midnight Base Edition и
  подписка. Поэтому в библиотеке только эти игры; другие появятся, если найден локальный `product.db` с установленными.
- [x] Тестов ядра: 50.

## Добавлено 15.12.2026: цвет лаунчера в настройках и папка для скачивания игр Epic

- [x] `[ui] accent = "#2BAD72"` в `config.toml`: секция ОФОРМЛЕНИЕ в настройках — 8 пресетов-свотчей
  (#2BAD72, #3FA9F5, #9B6BFF, #FF7A45, #F2C94C, #FF5C8A, #2BD7D7, #E6E6E6) + поле для своего `#RRGGBB`;
  живое превью (`applyTheme`: --fg, --fg-rgb, --fg-dim/line/ghost/soft), сохраняется кнопкой СОХРАНИТЬ.
  В `styles.css` все прозрачности акцента переведены на `rgba(var(--fg-rgb), α)`; фон всегда #0A0F0A.
- [x] `[downloads] install_dir = ""` в `config.toml`: поле «ПАПКА ДЛЯ СКАЧИВАНИЯ ИГР (EPIC GAMES)» + кнопка «ОБЗОР…»
  (Tauri-команда `pick_folder`: zenity/kdialog на Linux, PowerShell FolderBrowserDialog на Windows, osascript на macOS).
  Пусто = ~/Games. В legendary добавляется `--base-path <dir>` (играм с SDL и без). Steam спрашивает папку сам,
  Battle.net качает через свой клиент — для них настройка не применяется.
- [x] `components::epic_install_args(app, selected, languages, base_path)`, `epic_install_action`/`EpicProvider::install`
  берут папку из `cfg.downloads.install_dir`; `glctl install-args ... dir=/путь`; UI-мок `pick_folder`.
- [x] Проверено: 51 тест ядра; в браузерном демо клик по свотчу/hex меняет цвет всего интерфейса, ОБЗОР… заполняет
  папку, сохранение уходит с `ui.accent` и `downloads.install_dir`; `glctl install-args Fortnite lang=ru dir=/mnt/Games812`
  даёт `--base-path /mnt/Games812` перед именем игры. Живое окно не запускалось.

## Добавлено 15.12.2026: Battle.net без Steam (свой префикс под Proton) и прямой запуск игр

- [x] Новый модуль `crates/core/src/battlenet_launcher.rs`: Battle.net ставится в `<база>/Battle.net`
  (`downloads.install_dir`, пусто = ~/Games) в собственный Wine-префикс `Battle.net/pfx` под выбранным Proton:
  установщик `https://www.battle.net/download/getInstallerForGame?os=win&version=LIVE&gameProgram=BATTLENET_APP`
  (с проверкой PE-заголовка MZ), запуск `env WINEPREFIX=<pfx> WINEDLLOVERRIDES=locationapi=d <wine>
  Battle.net-Setup.exe --lang=ruRU "--installpath=C:\Program Files (x86)\Battle.net"`. Steam не используется.
- [x] Кнопка в настройках BATTLE.NET «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET» (команда `battlenet_install`) + статус
  `battlenet_launcher_status` (установлен / папка; опрос раз в 4 с после запуска установщика). Проверено: URL
  отдаёт PE-файл (MZ), демо-UI показывает блок и тост.
- [x] Карточки Battle.net-игр: вместо «ИГРАТЬ» две кнопки: «ИГРАТЬ БЕЗ BATTLE.NET» (команда `launch_direct`:
  exe игры через wine выбранного Proton в префиксе игры, без Battle.net и Steam) и «ИГРАТЬ ЧЕРЕЗ BATTLE.NET»
  (`launch`: наш Battle.net Launcher с `--exec="launch <код>"`, фолбэк battlenet:// если лаунчер не установлен).
  Прямой запуск: `wow`→`_retail_/Wow.exe`, `wowf`→`_forever_/Wow.exe`, `wowc`→`_classic_/`/`_classic_era_/`,
  Hearthstone, Diablo IV/III/II, Overwatch, SC2, WC3, Heroes; путь из product.db (`C:/...`) переводится в
  `pfx/drive_c/...`; `BattlenetProvider::db_path` ищет product.db сначала в нашем префиксе.
- [x] Тестов ядра: 54 (battlenet_launcher: пути от install_dir, скачивание/PE, поиск лаунчера и exe WoW Forever/Classic
  в префиксе). Оболочка собрана, в браузерном демо проверены кнопки карточки и блок установки.

## Исправлено 15.12.2026: установка Battle.net падала с BLZBNTBTS0000005C

- [x] Симптом: установщик Battle.net показывал «Не удается запустить Battle.net Update Agent» (BLZBNTBTS0000005C).
  Лог установщика (`pfx/drive_c/ProgramData/Battle.net/Setup/bna_2/Logs/...`): `Agent launch exception,
  path='C:\ProgramData\Battle.net\Agent\Agent.exe' error=2` (файл на месте, но CreateProcess не проходит).
- [x] Причина: запускали голый wine из Proton (`files/bin/wine` с WINEPREFIX). Agent.exe 32-битный, и в таком
  запуске он не поднимается. Решение: запускать через скрипт `proton run` выбранной сборки:
  `env STEAM_COMPAT_DATA_PATH=<база>/Battle.net STEAM_COMPAT_CLIENT_INSTALL_PATH=<корень Steam> [WINEDLLOVERRIDES=locationapi=d]
  <proton> run <exe> [args]`. WINEPREFIX не передаётся (его выставляет proton на `<data_path>/pfx`).
- [x] В `battlenet_launcher.rs` все действия (установщик, запуск Battle.net с `--exec=launch`, прямой запуск игры)
  переведены на `run_via_proton`; добавлены `proton_script`, `compat_data_path`; тест `actions_run_through_proton_script`
  (проверяет env и аргументы). Тестов ядра: 55.
- [x] Живьём: `proton run Battle.net-Setup.exe --lang=ruRU --installpath=...` доходит до установки, Agent.exe
  стартует (`Agent.9886/Agent.exe`), в префиксе появились `Battle.net Launcher.exe` и `Battle.net.exe`.
  Тестовые процессы закрыты. Установленная в тесте копия осталась в `~/Games/Battle.net/pfx`: кнопка в настройках
  теперь должна показать «BATTLE.NET УСТАНОВЛЕН».

## Исправлено 15.12.2026 (2): пустое окно входа Battle.net и незакрываемое окно

- [x] Симптом: после установки Battle.net запустился сам и открыл тёмное пустое окно с шестерёнкой,
  не закрывалось; лог клиента: `UAuth: tassadar Login URL is empty!` и дальше тишина.
- [x] Причина: под выбранным `Proton - Experimental` (11.0-100) CEF Battle.net не рисует содержимое окна
  входа (пробы: без флагов — пусто; `--in-process-gpu` — пусто; HardwareAcceleration=false — пусто).
  Под стабильным `Proton 11.0` с `--in-process-gpu` экран входа рисуется полностью (проверено скриншотом).
  Плюс окно «зависало» без возможности закрытия — убито через `wineserver -k`.
- [x] Решение в `battlenet_launcher.rs`: `pick_battlenet_proton` — если выбран Experimental, для Battle.net
  берётся стабильный Proton с наибольшей версией (`Proton 11.0`); `launch_battlenet_action` (кнопка
  «ОТКРЫТЬ BATTLE.NET») запускает `Battle.net.exe --in-process-gpu`; `launch_game_via_battlenet_action` тоже
  передаёт `--in-process-gpu`; `stop_battlenet` («ЗАКРЫТЬ BATTLE.NET») делает `wineserver -k` по префиксу.
- [x] UI: кнопки `#bnetOpenBtn` / `#bnetStopBtn` (видны при установленном Battle.net); опрос статуса после
  установки увеличен до 10 минут и останавливается сразу при появлении лаунчера; статус перепроверяется
  при возврате фокуса в окно. Подсказка показывает, каким Proton запускается Battle.net.
- [x] Новые команды: `battlenet_open`, `battlenet_stop`; `battlenet_launcher_status` отдаёт `proton`.
  Тестов ядра: 56 (`experimental_falls_back_to_stable_proton_for_battlenet`). Все тестовые процессы закрыты.

## Исправлено 15.12.2026 (3): окно входа Battle.net всё равно чёрное

- [x] Симптом: после прошлых правок окно всё равно не отрисовывалось (закрывалось по X нормально).
  Логи показывают: первый запуск с `--in-process-gpu`, затем самоперезапуск Battle.net с `--updatepid=<pid>`,
  который теряет аргументы.
- [x] Пробы (Proton 11.0 и Experimental, скриншоты + подсчёт яркости):
  `--in-process-gpu` / без флагов при HardwareAcceleration=true = чёрное окно (только шестерёнка/скроллбар);
  `WINE_VK_MANAGED_LINEAR=1` не помог; `--disable-gpu` = окно входа рисуется (оба Proton);
  `HardwareAcceleration=false` без флагов = тоже рисуется. Похоже на тот же класс проблемы, что
  proton-ge-custom#1020 (чёрный CEF-UI на NVIDIA/Wayland из-за GPU-буферов), там советуют `--disable-gpu`.
- [x] Решение: `ensure_software_rendering(cfg)` выставляет `Client.HardwareAcceleration="false"` в
  `Battle.net.config` (создаёт файл, если нет; вызывается и перед установщиком, и при запуске),
  `launch_battlenet_action` и `launch_game_via_battlenet_action` передают `Battle.net.exe --disable-gpu ...`
  вместо `--in-process-gpu`. Тестов 56 (проверяются флаг и запись конфига). Оболочка пересобрана.

## Документация и как продолжить (15.12.2026)

Проект тщательно задокументирован; при возвращении читать в таком порядке:
1. `README.md` (корень) — обзор, быстрый старт, структура.
2. `docs/ARCHITECTURE.md` — слои, потоки, ключевые сценарии, решения, ограничения.
3. `docs/modules/README.md` — карта модулей; далее страницы по нужному модулю (`docs/modules/*.md`, 20 модульных страниц + README:
   ядро, провайдеры, installs, components, requirements, proton, bootstrap, glctl, tauri-main, ui, data-files, testing).
4. `docs/PROVIDERS.md` — особенности магазинов (Steam/Epic/Battle.net), Proton, требования.
5. Этот файл (`docs/STATUS.md`) — что уже сделано и что осталось.

Текущее состояние (15.12.2026): тестов ядра **47/47**; живое окно и все фичи проверены на Linux (Arch, KDE Wayland);
лаунчер после проверок закрыт (запуск `./run.sh`). Реализовано: единая библиотека Steam (456, из них 454 купленных
через внутренний API по cookie) + Epic (67) + Battle.net; входы OAuth/OpenID без ключей; легендари скачивается сам;
установка Epic с прогрессом как в Steam (вес, скачано, скорость загрузки/записи, ETA, лог `install-logs/`, лимит
скорости `[downloads] speed_limit_mbps`), выбор компонентов SDL и языков Fortnite/Cyberpunk в модалке; требования
Steam/Epic в карточке; Proton из Steam для Epic; самоучёт времени; локальные профили (Telegram не сделан).

Известные ограничения: лимит скорости только Unix; Battle.net ставится/запускается схемой `battlenet://` (NGDP-загрузчика
нет); Epic-требования по slug из названия (часть игр без данных); языки SDL только у Fortnite; Windows живьём не проверялся.

Идеи следующих шагов: GOG как новый плагин; Windows-лимит скорости; Telegram-вход в профили; кеш библиотеки на диск;
прямой загрузчик Battle.net; выбор языков Cyberpunk как отдельные паки (уже есть); размеры компонентов SDL.

Исходная запись от 14.12.2026 (для истории):

## Сделано

- [x] Каркас проекта: воркспейс Cargo, ядро `crates/core`, оболочка `src-tauri`, UI `ui/`.
- [x] Модель данных: `Game`, `Action`, `ProviderStatus`, `LibraryReport`.
- [x] Контракт плагина `Provider` и реестр `Launcher` (плагины включаются конфигом).
- [x] Плагин Steam: Web API `GetOwnedGames`, локальный скан `libraryfolders.vdf` +
  `appmanifest_*.acf`, установка/запуск через `steam://`.
- [x] Плагин Epic: `legendary status`, `legendary list --json`, `legendary install/launch`.
- [x] Плагин Battle.net: чтение `product.db` (protobuf), запуск `battlenet://`,
  установка через `Action::Manual`.
- [x] `glctl` (CLI ядра): status, library, install, launch, init-config.
- [x] Тесты ядра: 10 штук, `cargo test -p launcher-core` проходит.
- [x] Проверка ядра на реальной машине: локальный скан нашёл установленные Steam-игры
  из `~/Steam/SteamGames`; фикстура Portal отдаёт `steam://install/400`.
- [x] Tauri-оболочка: команды get_config, save_config, statuses, library,
  install_game, launch_game; выполнение Action (xdg-open / spawn / cmd start).
- [x] Пиксельный двуцветный UI (два цвета, сетка, спрайты 12×12, три зоны:
  магазины, библиотека, панель игры; экран настроек). Проверен в браузере на демо-данных.
- [x] Документация: README, ARCHITECTURE, PROVIDERS, STATUS.

## Добавлено 14.12.2026 (вторая итерация)

- [x] `run.sh`: запуск в режиме разработки с проверками `cargo`, `tauri-cli`,
  `webkit2gtk-4.1` и подсказками команд установки.
- [x] Выбор Proton из Steam в настройках: модуль `crates/core/src/proton.rs` ищет
  `steamapps/common/Proton*` и `compatibilitytools.d/*`, UI показывает выпадающий
  список, выбор хранится в `[proton]` (`enabled`, `tool`).
- [x] Proton применяется при запуске игр Epic: `legendary launch <app> --wine <wine из Proton>`.
- [x] `glctl protons`; тесты `discovers_steam_and_custom_protons`,
  `launch_uses_selected_proton_wine` (итого 12 тестов).

## Проверено вживую 14.12.2026 (после установки зависимостей)

- Установлено: `webkit2gtk-4.1 2.54.5-1` (pacman, понадобился `pacman -Sy`: старая база давала 404),
  `tauri-cli 2.13.1` (`cargo install tauri-cli --version "^2" --locked`).
- Сгенерированы иконки `src-tauri/icons/` (пиксельные, два цвета): без `icons/icon.png`
  `tauri::generate_context!` падает на этапе компиляции даже при `bundle.icon = []`.
- `cargo build` в `src-tauri` прошёл; `./run.sh` собрал и открыл окно 812GLauncher.
- В живом окне: 16 установленных Steam-игр из `~/Steam/SteamGames` (Arkheron, Easy Red 2,
  Mount & Blade II, Path of Exile 2, Proton 11.0, Proton BattlEye Runtime и др.),
  Epic: «legendary не найден», Battle.net: «клиент не найден».
- Осталось для полной проверки: ключ Steam Web API/SteamID64, установка Legendary,
  клиент Battle.net.

## Добавлено 14.12.2026 (третья итерация: Steam-like UI)

- [x] Новый интерфейс: верхняя панель с вертикальным списком (НАСТРОЙКИ, БИБЛИОТЕКА,
  ПРОФИЛЬ), левая колонка (горизонтальный ряд магазинов с «БИБЛИОТЕКА» = все игры,
  фильтр ВСЕ / УСТАНОВЛЕНО / ДОСТУПНО, поиск, список игр без ярлыков и обложек,
  внизу поле АВТОРИЗОВАНО с логотипами), справа карточка игры как в Steam
  (название, кнопка ИГРАТЬ/УСТАНОВИТЬ, ОБ ИГРЕ, СОСТОЯНИЕ).
- [x] Иконка магазина в списке только у установленных игр; у доступных иконок нет.
- [x] Фильтр служебных программ Steam (Proton, рантаймы, общие библиотеки):
  живьём 16 записей -> 6 игр; тест `tools_are_filtered_out`.
- [x] Battle.net: установка и запуск только в бэкенде (`battlenet://`), из UI убраны
  заметки и кнопка «страница в Battle.net».
- [x] Экран ПРОФИЛЬ со статистикой и логотипами авторизованных магазинов.
- [x] Тестов ядра: 13. UI проверен в браузере и в живом окне (перезапуск через `run.sh`).

## Добавлено 14.12.2026 (четвёртая итерация: OAuth-вход и правка замечаний)

- [x] Proton: поиск идёт по всем библиотекам Steam из `libraryfolders.vdf` (а не только
  по `steamapps/common` основного корня). Живьём найдены 3 сборки: Proton - Experimental,
  Proton 11.0 (обе в `~/Steam/SteamGames`), Proton Hotfix.
- [x] Верхнее меню разделов снова горизонтальное: `⚙ НАСТРОЙКИ · ▦ БИБЛИОТЕКА · ● ПРОФИЛЬ`.
- [x] Авторизация только через OAuth/OpenID (новый модуль `auth.rs`):
  Steam — OpenID 2.0 (кнопка «ВОЙТИ ЧЕРЕЗ STEAM», локальный callback, проверка у Steam,
  SteamID64 + ник); Epic — OAuth 2.0 authorization code (кнопка «ВОЙТИ ЧЕРЕЗ EPIC»,
  код со страницы, токены, авто-обновление, запись сессии в `user.json` Legendary).
  Из настроек убраны поля ключа и SteamID; библиотека Epic тянется нативными API Epic
  (assets + catalog), а не `legendary list`.
- [x] Battle.net без входа (OAuth для лицензий не существует), всё в бэкенде.
- [x] Честное ограничение: Valve не отдаёт купленные игры по OpenID, поэтому без ключа
  Web API Steam показывает только установленные игры; ключ остался необязательным полем
  в `config.toml`.
- [x] Тестов ядра: 21 (auth: base64/query/ISO/URL/токены/assets/catalog; steam без ключа;
  epic на моке API; proton с фикстурой). Живые проверки: `glctl protons`, `glctl library`.
- [ ] Не проверено вживую: реальный вход в Steam и Epic (нужны аккаунты, капча/2FA в браузере).

## Добавлено 14.12.2026 (пятая итерация: иконки S/E/B, время в игре, профили)

- [x] Иконки магазинов: буква в квадратике 9×9 (Steam — S, Epic — E, Battle.net — B),
  один и тот же глиф в фильтрах, списке, карточке, поле «АВТОРИЗОВАНО» и профиле.
- [x] Время в игре: Steam — из `userdata/<id>/config/localconfig.vdf` (Playtime, сек),
  если Web API не дал; Epic/Battle.net и всё, что магазин не отдаёт — учитывает сам
  лаунчер (`playtime.rs`: сессия при запуске, фоновый монитор раз в 15 с закрывает её по
  исчезновению процесса, данные в `playtime.json`). В карточке: «В ИГРЕ» (сумма) и
  «ИЗ НИХ УЧТЕНО ЛАУНЧЕРОМ». Живьём: Path of Exile 2 — 3 мин, Schedule I — 18 мин,
  Total War: WARHAMMER III — 15 мин (Steam localconfig).
- [x] Профили: локальная регистрация (`profiles.rs`, `profiles.json`): ник выбирает сам
  пользователь (2..24 символа), переключение и выход; экран ПРОФИЛЬ переделан под это.
  Кнопка «ВОЙТИ ЧЕРЕЗ TELEGRAM» пока заглушка (нужны бот и домен, см. README).
- [x] Steam: в настройках снова есть поле «ШАГ 2: КЛЮЧ STEAM WEB API» с кнопкой «ГДЕ ВЗЯТЬ»
  (Valve не отдаёт купленные игры по OpenID — проверено: `games/?tab=all` редиректит на
  логин, `dynamicstore/userdata` отдаёт пустой `rgOwnedApps`, `GetOwnedGames` без ключа 401).
  Вход через Steam вживую сработал: в config.toml `steam_name = "MYM812"`.
- [x] Тестов ядра: 26.

## Добавлено 14.12.2026 (шестая итерация: библиотека Steam как у Hydra, самообеспечение Epic, Battle.net вход, время)

- [x] Иконки магазинов: буква 3×5 внутри квадратика 9×9 с отступом от рамки; логотип
  приложения из шапки убран (осталась надпись 812 GLAUNCHER).
- [x] Steam: разобрала Hydra Launcher (исходники `hydra-core/src/steam_store_rpc.rs`,
  `steam_openid.rs`): Hydra не использует Web API ключ — вход идёт в ОКНЕ приложения
  (постоянный профиль + cookie магазина), затем внутренний вызов магазина
  `store.steampowered.com/um/Player/GetOwnedGames/?input_protobuf_encoded=<base64>`
  (protobuf). Сделала так же: кнопка «ПОДТЯНУТЬ БИБЛИОТЕКУ STEAM» открывает окно входа
  `store.steampowered.com/login`, JS в окне делает fetch с cookie и шлёт protobuf-ответ
  (base64) POST-формой на локальный сервер лаунчера; ядро (`steam_store.rs`) собирает
  запрос и разбирает ответ, кэш `steam-store-owned.json`; провайдер Steam подмешивает
  купленные игры и их `playtime_minutes`. Поле ключа Web API из интерфейса убрано.
  Проверено: без cookie магазин отдаёт пустой ответ (200 octet-stream), unit-тесты
  на protobuf-кодирование и разбор; живой вход — за пользователем (кнопка в настройках).
- [x] Время в игре: ошибка найдена — `localconfig.vdf` хранит Playtime в МИНУТАХ, а не в
  секундах (делили на 60). Исправлено: Path of Exile 2 = 234 мин, Schedule I = 1133 мин,
  Total War: WARHAMMER III = 956 мин, Bannerlord = 26, Easy Red 2 = 21. Самоучёт Epic/
  Battle.net (playtime.json) без изменений.
- [x] Epic Games без ручной установки: `bootstrap.rs` — движок загрузки (legendary, ~3 МБ)
  скачивается автоматически в `~/.config/812glauncher/bin/legendary` из GitHub Releases
  (последний релиз через API, запасной тег 0.21.1). Проверено живьём: `glctl preflight
  epic install` скачал бинарь 3 093 622 байт. Перед установкой/запуском в приложении
  выполняется preflight: вход Epic (fatal), движок (fatal, скачивается), Proton на Linux
  при запуске (fatal). Поле пути к legendary из настроек убрано.
- [x] Battle.net: вход через окно `account.battle.net` (тот же механизм) -> JS берёт
  `account.battle.net/api/games-and-subs` -> кэш `battlenet-web.json` (гибкий разбор
  JSON + сырой ответ для донастройки). Купленные игры показываются в библиотеке как
  ДОСТУПНО, кнопка УСТАНОВИТЬ по-прежнему открывает battlenet://. Честно: прямого
  загрузчика Blizzard (TACT/NGDP) пока нет — отдельный модуль.
- [x] Тестов ядра: 32. Сборка Tauri и живое окно проверены (скриншот).

## Добавлено 15.12.2026 (седьмая итерация: Steam-библиотека заработала, Epic без зависаний)

- [x] Steam: причина «игр нет» найдена: в protobuf-запросе магазина `Player/GetOwnedGames`
  поле 1 (`steamid`) это **varint** (тег 0x08), а не fixed64 (0x09). С fixed64 магазин
  отвечает 200 и пустым телом. Исправлено в `steam_store::encode_request`.
- [x] Steam: окно входа теперь только для логина (UA десктопного Chrome, без мобильной
  вёрстки). Сессию забираем из cookie-файла WebKit (`<app_data>/steam-web/cookies`,
  Netscape-формат, `#HttpOnly_store.steampowered.com ... steamLoginSecure`), а запрос
  делает Rust (`cookie_header_from_netscape` + `fetch_owned_games`), без JS и POST-форм
  (их блокировал mixed content https→http-локальный сервер). Проверено живьём на cookie
  пользователя: **454 игры Steam** (348 с наигранным временем), кэш
  `steam-store-owned.json`, `glctl steam-store <cookies-файл>` — ручная проверка.
- [x] Epic: тормоза 30-60 с и «виснет при перезапуске» — это были последовательные запросы
  карточек каталога (по одному на игру, с таймаутом 25 с) в синхронных Tauri-командах
  (блокировали главный поток). Теперь: пакетный `bulk/items?id=..&id=..` пачками по 25,
  кэш названий `epic-catalog-cache.json`, а `library`/`statuses`/`epic_login_finish`
  асинхронные (spawn_blocking). Библиотека: 523 игры (Steam 456 + Epic 67), сборка
  0.46 с (было 1+ минута).
- [x] Battle.net: тот же принцип, окно входа -> cookie для account.battle.net -> Rust
  запрос `api/games-and-subs` (JS-транспорт убран).
- [x] Тестов ядра: 33. Живое окно: 523 игры, счётчики STEAM 456 / EPIC 67, авторизовано S+E.

## Добавлено 15.12.2026 (восьмая итерация: видимый прогресс установки Epic)

- [x] Почему «нажал установить Fortnite и ничего»: (1) установка шла через `Command::spawn`
  с наследованием stdio, то есть весь вывод legendary уходил в лог лаунчера, а интерфейс
  ничего не показывал; (2) нажатие совпало с тем, что процесс лаунчера был остановлен
  (журнал: unit run.sh завершился через 1 мин 31 с после старта, legendary успел создать
  metadata в 00:20:02-00:20:10 и был убит вместе с лаунчером; installed.json не появился).
- [x] Новый модуль `installs.rs`: установка Epic запускается через `spawn_install`
  (piped stdout/stderr, разбор строк прогресса вида `[###  ] 12.34% (...)`,
  состояние в `installs.json`: starting/downloading/installing/done/error + текст ошибки).
- [x] Tauri: команда `install_states`; при `install` для Epic `run_action` пишет состояния
  и не ждёт процесс; при exit code != 0 сохраняется последняя строка stderr как ошибка.
- [x] UI: карточка игры опрашивает `install_states` каждые 1.2 с: кнопка «УСТАНОВКА N%»
  (disabled), полоса прогресса, строка прогресса, по завершении — тост и обновление
  библиотеки (игра становится УСТАНОВЛЕНА), при ошибке — тост и текст ошибки в карточке.
  Демо-режим в браузере тоже показывает прогресс.
- [x]Тестов ядра: 36 (parse_percent, state_file_roundtrip, spawn_install с настоящим
  процессом sh: 50% → done).
- [x] Лаунчер запущен отсоединённым (`setsid nohup ./run.sh ...`) — не умирает вместе с
  терминальной сессией.

## Добавлено 15.12.2026 (девятая итерация: карточка установки как в Steam, лимит скорости, системные требования)

- [x] `installs.rs` расширен: разбор строк легендари `Install size:`, `Download size:`,
  `= Progress: ... ETA: HH:MM:SS`, `- Downloaded: X MiB`, `+ Download - X MiB/s (raw)`,
  `+ Disk - X MiB/s (write)`. В installs.json: install_size_mb, download_size_mb,
  downloaded_mb, download_speed_mbps, disk_write_mbps, eta, speed_limit_mbps.
- [x] Карточка установки: кнопка «УСТАНОВКА N%», полоса, и блок как в Steam:
  ВЕС ИГРЫ, СКАЧАНО (X / Y (N%)), СКОРОСТЬ ЗАГРУЗКИ (с пометкой ЛИМИТ), ЗАПИСЬ НА ДИСК,
  ОСТАЛОСЬ.
- [x] Ограничение скорости: `[downloads] speed_limit_mbps` в конфиге + поле в настройках
  (секция ЗАГРУЗКИ). Реализовано в `spawn_install`: поток-контроллер раз в 400 мс считает
  скорость по «Downloaded:», при превышении лимита шлёт `kill -STOP` загрузчику на долю
  окна и снимает `kill -CONT` (средняя скорость прижимается к лимиту). Только Unix;
  у legendary своего лимита нет (проверено в --help и в исходниках).
- [x] Системные требования (`requirements.rs`): Steam — appdetails `pc_requirements`
  (l=russian, HTML вычищается в список «- ОС: ...»), Epic — store-content API по slug
  (slug из названия; systems[].details[] -> минимум/рекомендуемые, поля переведены),
  Battle.net — данных нет. Кэш `requirements-cache.json`. Команда Tauri
  `game_requirements`; карточка грузит лениво при открытии и показывает
  «МИНИМАЛЬНЫЕ» / «РЕКОМЕНДУЕМЫЕ» + источник. Живьём: Steam 620 выдал минимум,
  Epic «Limbo» — минимум и рекомендуемые.
- [x] Тестов ядра: 41. Живое окно перезапущено (detached через setsid).

## Добавлено 15.12.2026: выбор языков Fortnite в окне установки

- [x] В SDL v16 языки Fortnite — это теги `Lang*` внутри обязательных и опциональных
  компонентов (Langde, Langes419, LangesES, Langfr, Langit, Langpl, Langru, LangzhCN и их
  `...Optional`), английский = базовые файлы без тега. Добавлена `languages_for("Fortnite")`
  (8 языков), поле `languages` в `EpicOptions` (ответ команды `epic_components`).
- [x] `epic_install_args(app_name, selected, languages)`: `languages = None` оставляет все
  языки (как SDL по умолчанию), `Some([...])` выбрасывает Lang*-теги (включая Optional)
  невыбранных языков; английский (пустой тег "") остаётся всегда.
- [x] Модалка установки: под компонентами секция «ЯЗЫКИ (ВЫБРАНО: N ИЗ 8; АНГЛИЙСКИЙ
  ВХОДИТ ВСЕГДА)», строка English (всегда включена), 8 переключаемых языков; выбор
  запоминается на сессию (`state.compLangChoice`), по умолчанию включены все языки.
- [x] Живьём: Fortnite `lang=ru` -> Install size 39830.88 MiB (38.9 ГБ), Download size
  37058.34 MiB (36.2 ГБ), 49935 чанков (все языки: 44355 MiB / 40688 MiB / 55732 чанка);
  в config.ini сохранён только Langru; EOFError нет.
- [x] Тестов ядра: 47. После проверок лаунчер и legendary закрыты (новое правило
  Мирослава: закрывать всё, что тестировала).

## Добавлено 15.12.2026: выбор дополнительных компонентов Epic (SDL) в интерфейсе

- [x] `crates/core/src/components.rs`: данные SDL берутся из того же API, что у legendary,
  `https://api.legendary.gl/v1/sdl/<key>.json` (ключи Fortnite, Ginger; префикс app_name),
  ответ кэшируется в `data_dir/sdl-<key>.json`, есть встроенный офлайн-запас.
  Актуальные компоненты Fortnite (версия SDL 16): `__required` = «Fortnite Core, Battle
  Royale, and Save the World» (38 тегов, все языки уже внутри), опционально
  `epic_assets` (Epic Quality Assets) и `high_assets` (High Quality Assets), по 28/27 тегов.
  Cyberpunk 2077 (Ginger): 10 языковых паков озвучки (`ru` -> voice_ru_ru и т.д.),
  обязательных компонентов нет. ВАЖНО: старые «chunk0/chunk10/stw» из исходников
  legendary 0.21.1 неактуальны: runtime подтягивает SDL v16 с семантическими тегами.
- [x] `epic_install_args(app_name, selected)`: при наличии SDL вызов
  `install --yes --install-tag "" --install-tag <required...> --install-tag <optional...> <id>`
  (повторяемый `--install-tag`, пустой тег = файлы без тегов); без SDL — `--skip-sdl`.
  Передача `--install-tag` отключает интерактивный sdl_prompt в legendary.
- [x] Живьём: Fortnite с `high_assets` -> установка стартует без вопросов, Install size
  46712.80 MiB (45.6 ГБ), Download size 43898.29 MiB (42.9 ГБ), 59236 чанков;
  без опций — 44355 MiB / 40688 MiB, 55732 чанка. EOFError нет.
- [x] Tauri: `epic_components(id)` (async, refresh из API) и `install_game(..., components)`;
  в ядре `epic_install_action(cfg, id, selected)`; glctl: `components <id>`, `install-args <id> [sel...]`.
- [x] UI: кнопка УСТАНОВИТЬ у Epic-игр с SDL открывает пиксельное модальное окно
  «КОМПОНЕНТЫ УСТАНОВКИ»: обязательные `[■]` (не снимаются), опциональные `[ ]`/`[X]`
  с описанием и именем тега, кнопка «УСТАНОВИТЬ (+N)», ОТМЕНА, Esc/клик по фону закрывают.
  Выбор запоминается в сессии (state.compChoice). У игр без SDL установка как раньше.
- [x] Тестов ядра: 45. Живое окно перезапущено.

## Исправлено 15.12.2026: EOFError у Fortnite (selective downloads)

- [x] Ошибка `код 1: EOFError: EOF when reading a line`: у Fortnite в legendary есть
  selective downloads (`_fortnite_sdl`: __required = Fortnite Core, опционально stw,
  hd_textures, языковые паки), и без флага legendary вызывает `input()` в `sdl_prompt`.
  У нас stdin = /dev/null -> EOFError. Добавила `--skip-sdl` в `EpicProvider::install`
  (обязательные теги, для Fortnite это Fortnite Core). Живьём проверено: установка
  стартует без вопросов, Install size 44355 MiB (43.3 ГБ), Download size 40688 MiB
  (39.7 ГБ), реальные строки прогресса совпадают с парсером (`= Progress`, `- Downloaded`,
  `+ Download`, `+ Disk`); тестовый запуск остановлен через 18 с (507 МБ в ~/Games/Fortnite,
  установка возобновляемая).
- [x] Лог установки на диске: `~/.config/812glauncher/install-logs/<store>_<id>.log`
  (stdout/stderr legendary, сбрасывается на каждый запуск) — чтобы разбирать ошибки целиком,
  а не по последней строке.
- [x] Тестов ядра: 41.

## Не проверено живьём (нужно от пользователя)

- Сборка GUI Tauri: на машине нет системного пакета `webkit2gtk-4.1`
  (нужен `sudo pacman -S --needed webkit2gtk-4.1 base-devel curl`) и `tauri-cli`.
  Требуется согласие на установку пакета.
- Steam Web API с настоящим ключом (нужен ключ и SteamID64).
- Epic: `legendary` не установлен (`pip install legendary-gl`, затем `legendary auth`).
- Battle.net: клиент на машине не найден, `product.db` отсутствует; парсер проверен
  на синтетической фикстуре, повторяющей схему Lutris.

## Следующие шаги

1. Установить `webkit2gtk-4.1` + `tauri-cli`, запустить `cargo tauri dev`, проверить
   окно и связать UI с ядром вживую.
2. Ввести ключ Steam, SteamID64 и проверить получение купленных игр.
3. Поставить Legendary, войти, проверить список Epic и установку пробной бесплатной игры.
4. При наличии клиента Battle.net проверить чтение реального `product.db`.
5. Кеш библиотеки на диск, прогресс установки Epic, плагин GOG.

## Заметки

- Проект в `/home/mym812/812WEB/812GLauncher`.
- Имя выбрал Мирослав: 812GLauncher.
- Стек утверждён: Tauri 2 + Rust; Epic через Legendary.
- Правило проекта: ядро не трогаем, всё новое отдельными плагинами.

- Автообновления и GitHub 17.12.2026:
  - создан приватный репозиторий исходников `812web-lab/812GLauncher` (ветка `main`, первый коммит `4a0aba2`), код закрыт;
  - создан публичный репозиторий релизов `812web-lab/812GLauncher-releases` (README + только будущие AppImage, exe, latest.json);
  - ядро: новый модуль `crates/core/src/update.rs` (`check_update`, `is_newer`, `select_asset`, `download_asset`,
    `sha256_hex`, `linux_apply_script`, `write_linux_apply_script`), зависимость `sha2 0.10`, 5 новых тестов, всего 78;
  - оболочка: команды `app_version`, `check_update`, `install_update`, `update_progress`; `install_update` на Linux требует
    `APPIMAGE`, подменяет AppImage через `apply-update.sh` и перезапускает лаунчер, на Windows запускает установщик с `/S`;
  - UI: вкладка «ОБНОВЛЕНИЯ» с проверкой, заметками, прогрессом, установкой; тихая проверка при старте; демо-данные в `MOCK`;
  - `bundle.active` включён (`true`), добавлен `.github/workflows/release.yml`: сборка AppImage (Ubuntu 22.04) и NSIS exe
    (Windows) по тегу `vX.Y.Z` или вручную, публикация в публичный репозиторий релизов через секрет `RELEASES_TOKEN`
    (секрет создан в приватном репозитории, в лаунчер не вшивается);
  - обновлены `README.md`, `docs/modules/core-update.md`, `docs/modules/tauri-main.md`, `docs/modules/ui.md`;
  - реальная сборка/публикация первого релиза через Actions ещё не запускалась, Windows-компиляция проверена кросс-проверкой.

- Переход на публичный репозиторий и окно запуска 17.12.2026:
  - `812web-lab/812GLauncher` открыт (public), релизы и `latest.json` теперь в нём же; workflow использует
    встроенный `GITHUB_TOKEN` и `contents: write`, секрет `RELEASES_TOKEN` удалён;
  - первый релиз `v0.1.1` собран GitHub Actions: AppImage (107 МБ) и Windows NSIS exe (326 МБ) опубликованы в
    `812web-lab/812GLauncher/releases/tag/v0.1.1`, `latest.json` доступен без авторизации;
  - исправлена сборка AppImage: MangoHud-библиотеки хранятся в ресурсах как `.so.gz` и распаковываются в
    `data_dir/mangohud/lib` (`flate2`), чтобы `linuxdeploy` не проверял ldd у бинарников с glibc 2.43;
  - добавлено окно запуска `ui/splash.html` + `startup_begin`/`startup_status` в `main.rs`: проверка обновлений
    с 5 попытками по 2.5 с, прогресс скачивания/установки, автономный режим без сети, автоматическая подмена
    AppImage/запуск установщика; главное окно создаётся скрытым и показывается после проверки;
  - `check_update_with_timeout` в ядре; тестов по-прежнему 78.

- Версия и обратная связь 17.12.2026 (локально, в GitHub не публиковалось):
  - в верхней панели добавлен бейдж `#launcherVersion` (значение из `app_version`); версия сборки поднята до 0.1.2;
  - внизу «ПРОФИЛЯ» добавлен блок «ОБРАТНАЯ СВЯЗЬ» с кнопками-заглушками «СООБЩИТЬ О БАГЕ» и
    «ПРЕДЛОЖИТЬ ОБНОВЛЕНИЕ» (тост о будущей отправке через Telegram-бота); 78 тестов, `cargo build` и `node --check` проходят.

- Системная информация Windows 17.12.2026 (локально, не публиковалось):
  - `sysinfo.rs`: ветка `collect_windows()` через PowerShell/WMI (Win32_OperatingSystem, Win32_Processor,
    Win32_VideoController, реестр CurrentVersion и qwMemorySize), NVIDIA уточняется через `nvidia-smi`;
    запасной путь ОЗУ через `GlobalMemoryStatusEx`; `parse_windows_sysinfo` + тест (всего 79 тестов);
  - Tauri-команда `system_info` стала асинхронной (`spawn_blocking`), чтобы окно не подвисало на время сбора.
