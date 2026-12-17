# Steam: steam_store.rs и providers/steam.rs

## steam_store.rs — купленные игры через внутренний API магазина (метод Hydra)

Steam Web API требует ключ, поэтому используется внутренний protobuf-эндпоинт магазина:

- `encode_request(steam_id) -> Vec<u8>` — protobuf-запрос `Player/GetOwnedGames`: поле 1 `steamid` кодируется
  **varint** (`0x08` + varint), а не fixed64 — из-за fixed64 API возвращал пустое тело; поле 3 (include_played_free_games) = 1.
- `request_url(steam_id)` — `https://store.steampowered.com/um/Player/GetOwnedGames/?input_protobuf_encoded=<base64url>`
  (использовался на раннем этапе из JS окна входа).
- `parse_owned_games(bytes) -> Vec<StoreGame>` — разбор protobuf-ответа (список `games`: `appid`, `name`?, `playtime_forever` (минуты)).
- `cookie_header_from_netscape(text, host)` — из Netscape-cookie файла WebKit (строки `#HttpOnly_<host>  TRUE ... name value`)
  собирает `name=value; ...` для нужного хоста; `has_steam_session(cookie_header)` — есть ли `steamLoginSecure`.
- `fetch_owned_games(http, steam_id, cookie_header)` — `get_bytes_with_cookie` к эндпоинту + `parse_owned_games`.
- Кэш: `cache_path()` = `data_dir/steam-store-owned.json`; `struct StoreCache { steam_id, fetched_epoch, games }`,
  `load_cache()`, `save_cache(steam_id, &[StoreGame])`. Именно этот файл читает провайдер Steam.
  Проверено на аккаунте Мирослава: 454 игры (348 с временем в игре).

Cookie для запроса Rust берёт из файла WebKit-окна входа: `~/.local/share/com.812web.glauncher/steam-web/cookies`
(каталог `data_directory("steam-web")` окна Tauri; см. `tauri-main.md`).

## providers/steam.rs — плагин библиотеки Steam

`SteamProvider::new(http)`; состояние кэша читается из `steam-store-owned.json`, локальные данные — с диска.

- `library_folders(root) -> Vec<PathBuf>` — разбор `steamapps/libraryfolders.vdf` (все библиотеки Steam).
- `scan_local(roots) -> Vec<Game>` — по `steamapps/*/appmanifest_*.acf` (VDF: appid, name, installdir, SizeOnDisk)
  собирает установленные игры: `installed=true`, `install_path`, `size_bytes`, `source=Local`.
- `is_tool_or_runtime(appid, title)` — фильтр служебных программ: список `TOOL_APPIDS` (Proton, Steam Linux Runtime,
  Steamworks Shared и т.п.) + совпадения по названию (Proton, Steam Linux Runtime, Steamworks, Runtime, Redistributable).
  Без фильтра в библиотеке было 16 «игр», осталось 6 установленных.
- `local_playtime_minutes(roots)` и `parse_localconfig_playtimes(text)` — время из `userdata/<id>/config/localconfig.vdf`
  (секция `Software/Valve/Steam/apps/<appid>/Playtime`). Значение VDF **в минутах** (раньше ошибочно делили на 60).
- `status(cfg)`: не залогинен → `NotConfigured` / «Вход через Steam не выполнен»; готов → `Ready`
  «Вход выполнен: <ник>. Купленные игры подтянуты: N».
- `library(cfg)` объединяет купленные игры (`SteamStoreCache`, `source=Account`) с локальными установленными:
  проставляет `installed`, `install_path`, `size_bytes`; кладёт в `extra` минуты в игре (`playtime_forever` из API +
  локальные из `localconfig.vdf`, поле-ключ см. код) для карточки «В РЕЖИМЕ».
- `install` → `Action::OpenUrl { url: "steam://install/<appid>" }`; `launch` → `Action::OpenUrl { url: "steam://run/<appid>" }`
  (установку и запуск Steam-игр делает клиент Steam, лаунчер только открывает схему).
