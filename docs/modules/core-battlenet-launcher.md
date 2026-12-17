# battlenet_launcher.rs — Battle.net без Steam (свой префикс под Proton)

Зачем: Battle.net нативно не работает на Linux, а через Steam + Proton к лаунчеру добавляется
Steam-клиент (CEF, ~3 ГБ) и Battle.net (~3 ГБ), и на игру не остаётся памяти. Этот модуль ставит
Battle.net в собственный Wine-префикс под выбранным в настройках Proton (без Steam) и умеет
запускать игру напрямую, вообще без Battle.net.

## Раскладка на диске

База — та же, что для Epic: `downloads.install_dir` из `config.toml`, пусто = `~/Games`.
- `<база>/Battle.net/Battle.net-Setup.exe` — официальный установщик (`INSTALLER_URL` =
  `https://www.battle.net/download/getInstallerForGame?os=win&version=LIVE&gameProgram=BATTLENET_APP`).
- `<база>/Battle.net/pfx` — Wine-префикс (`WINEPREFIX`).
- Внутри префикса: `drive_c/Program Files (x86)/Battle.net/Battle.net Launcher.exe` (или `Battle.net.exe`),
  `drive_c/ProgramData/Battle.net/Agent/product.db` — его первым ищет `BattlenetProvider::db_path(cfg)`.

## Функции

- `base_dir / bnet_dir / prefix_dir / installer_path(cfg)`.
- `download_installer(cfg, http)` — GET `INSTALLER_URL`, проверка PE-заголовка «MZ» и размера (>100 КБ),
  запись в `<база>/Battle.net/Battle.net-Setup.exe`.
- `find_launcher_exe(cfg)` — поиск Battle.net Launcher/Battle.net.exe в нашем префиксе (и на Windows).
- `proton_script(cfg)` — путь к скрипту `proton` выбранной сборки (из `proton::discover`, по `proton.tool`),
  иначе ошибка «Proton не выбран...». ВАЖНО: запускать Battle.net нужно именно через скрипт proton
  (`proton run`), а не голым wine из Proton: иначе установщик падает с BLZBNTBTS0000005C («не удается
  запустить Battle.net Update Agent»), в логе `Agent launch exception, path='C:\ProgramData\Battle.net\Agent\Agent.exe'
  error=2` (Agent.exe 32-битный, голый wine его не поднимает). `proton run` сам готовит префикс (32-бит, DXVK).
- `run_via_proton(cfg, data_path, exe, extra_args, extra_env)` — `Action::Run { program: "env", args:
  ["STEAM_COMPAT_DATA_PATH=<папка с pfx>", "STEAM_COMPAT_CLIENT_INSTALL_PATH=<корень Steam>", ...extra_env,
  "<proton>", "run", "<exe>", ...] }`. WINEPREFIX не передаём (его ставит proton: `<data_path>/pfx`).
  `STEAM_COMPAT_DATA_PATH` для нашего Battle.net = `<база>/Battle.net`; корень Steam ищется вверх от скрипта
  proton (папка с `steamapps`). `compat_data_path(prefix)` — из `.../pfx` берёт родителя.
- `pick_battlenet_proton(cfg)` / `proton_script(cfg)` / `proton_used_name(cfg)` — выбор Proton именно для Battle.net:
  если в настройках выбран `Proton - Experimental`, берётся стабильный `Proton N.x` с наибольшей версией
  (15.12.2026: под Experimental 11.0-100 окно входа Battle.net остаётся чёрным/пустым, под Proton 11.0 рисуется).
- `ensure_software_rendering(cfg)` — пишет `Client.HardwareAcceleration = "false"` в
  `%APPDATA%/Battle.net/Battle.net.config` (создаёт конфиг при необходимости, до запуска установщика тоже).
- `find_battlenet_exe(cfg)` — предпочитает `Battle.net.exe` (Chromium-оболочка) рядом с `Battle.net Launcher.exe`.
- `launch_battlenet_action(cfg)` — «ОТКРЫТЬ BATTLE.NET»: запуск `Battle.net.exe --disable-gpu` через Proton.
  Проверено на этой машине (KDE Wayland + NVIDIA RTX 4060, 15.12.2026): с аппаратным рендером CEF окно
  входа остаётся чёрным и с `--in-process-gpu`, и без него, под Proton Experimental и под Proton 11.0;
  с `--disable-gpu` ИЛИ с `HardwareAcceleration=false` (без флагов) окно входа рисуется полностью.
  Поэтому делаем оба: флаг + конфиг (конфиг переживает перезапуск клиента без аргументов, напр. `--updatepid`).
- `stop_battlenet(cfg)` — «ЗАКРЫТЬ BATTLE.NET»: `<proton>/files/bin/wineserver -k` с `WINEPREFIX=<pfx>`;
  закрывает и зависшее/незакрываемое окно Battle.net (на Windows — `taskkill /IM Battle.net.exe /F`).
- `launch_game_via_battlenet_action` передаёт `--disable-gpu --exec=launch <код>` в `Battle.net.exe` (и правит конфиг).
- `installer_run_action(cfg, installer)` — `proton run Battle.net-Setup.exe --lang=ruRU "--installpath=C:\Program Files (x86)\Battle.net"`
  с `WINEDLLOVERRIDES=locationapi=d` (на Windows — прямой запуск exe).
- `install_action(cfg, http)` — проверяет Proton, качает установщик и возвращает `(Action, путь установщика)`.
- `launch_game_via_battlenet_action(cfg, game)` — `Battle.net Launcher.exe --exec="launch <код>"`
  (`WoW`, `WoWF`, `WoWC`, `WTCG`...): клиент сам скачивает/обновляет и запускает игру. Если лаунчер не
  установлен, `BattlenetProvider::install/launch` откатываются на `battlenet://<код>`.
- `game_install_fs_path(cfg, raw)` — путь из `product.db` (`C:/Program Files (x86)/...`) → файловая
  система: префикс берётся из `product.db` (`.../pfx/drive_c/...`) или наш `prefix_dir`.
- `exe_candidates(code)`: `wow` → `_retail_/Wow.exe`, `wowf` → `_forever_/Wow.exe`,
  `wowc/wow_classic/wow_classic_era` → `_classic_/Wow.exe` (| `_classic_era_` | `_anniversary_`),
  `wtcg` → `Hearthstone.exe`, `fen` → `Diablo IV.exe`, `d3` → `Diablo III.exe`, `osi` → `D2R.exe`,
  `pro` → `Overwatch.exe`, `s2` → `StarCraft II.exe`, `w3` → `Warcraft III.exe`, `hero` → `Heroes of the Storm.exe`;
  фолбэк — единственный не-служебный exe в корне папки игры.
- `launch_direct_action(cfg, game)` — прямой запуск exe игры через `proton run` в префиксе
  игры (из product.db или наш), без Battle.net и Steam. На Windows — просто запуск exe.

## Сценарий в UI

1. Настройки → BATTLE.NET → «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET» (команда `battlenet_install`): скачивает
   установщик, создаёт префикс и открывает мастер установки под Proton; статус `battlenet_launcher_status`
   опрашивается раз в 4 с, пока не появится `Battle.net Launcher.exe`. Steam не применяется.
2. Карточка Battle.net-игры: «ИГРАТЬ БЕЗ BATTLE.NET» (`launch_direct`) и «ИГРАТЬ ЧЕРЕЗ BATTLE.NET»
   (`launch` → наш Battle.net с `--exec=launch`). У не установленной — «УСТАНОВИТЬ» + «ИГРАТЬ ЧЕРЕЗ BATTLE.NET».
