# proton.rs — Proton из Steam

- `struct ProtonTool { name, dir, script, wine: Option<String>, source: String }`
  - `name` — отображаемое имя («Proton 11.0», «Proton - Experimental», «GE-Proton…»);
  - `dir` — папка сборки; `script` — файл `proton`; `wine` — `files/bin/wine64`/`dist/bin/wine`, если есть;
  - `source` — `"steam"` (steamapps/common/Proton*) или `"custom"` (compatibilitytools.d).
- `steam_roots_for(cfg)` — корни Steam: `steam.local_roots` из конфига (если заданы), иначе `paths::steam_roots()`,
  плюс библиотеки из `libraryfolders.vdf` (`providers::steam::library_folders`).
- `discover(cfg) -> Vec<ProtonTool>` — сканирует `steamapps/common/Proton*` и `compatibilitytools.d/*` (в каждом корне);
  дубликаты (симлинки) отбрасываются по каноническому пути; сортировка по имени.
  На машине Мирослава найдены: Proton - Experimental, Proton 11.0, Proton Hotfix.
- `resolve_wine(cfg) -> Option<PathBuf>` — если `proton.enabled` и `proton.tool` задан и найден в `discover` —
  возвращает путь к wine этой сборки; иначе `None`. Используется в `EpicProvider::launch` (`--wine`).
  Steam-игры запускаются через клиент Steam и используют его собственный Proton.
- Battle.net (`battlenet_launcher.rs`) использует не `resolve_wine`, а скрипт `proton run` выбранной сборки:
  `pick_battlenet_proton(cfg)` (если выбран `Proton - Experimental`, для Battle.net берётся стабильный Proton
  с наибольшей версией; проверено 15.12.2026: под Experimental окно входа Battle.net чёрное), плюс
  `STEAM_COMPAT_DATA_PATH=<база>/Battle.net`, `STEAM_COMPAT_CLIENT_INSTALL_PATH=<корень Steam>`,
  `WINEDLLOVERRIDES=locationapi=d` для установщика.

В UI список Proton показывается в настройках (селект `proton_tool`, команда `proton_tools`), а также `glctl protons`.
