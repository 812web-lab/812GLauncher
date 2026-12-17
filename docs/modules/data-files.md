# Файлы на диске: кто что пишет и читает

## Папка данных лаунчера: `~/.config/812glauncher` (`paths::data_dir()`; override `812GLAUNCHER_HOME`)

| Файл / папка | Кто пишет | Назначение |
|---|---|---|
| `config.toml` | `config.rs` (`Config::save`), UI через `save_config` | настройки: `[steam] [epic] [battlenet] [proton] [downloads]` (описание полей в `core-paths-config.md`) |
| `bin/legendary` | `bootstrap::ensure_legendary` | движок установки/запуска Epic (0.21.1, ~3.1 МБ), chmod +x |
| `installs.json` | `installs.rs` (`spawn_install`, потоки чтения) | прогресс/ошибки установок, ключ `store:id` (`InstallState`) |
| `install-logs/<store>_<id>.log` | `installs::spawn_install` | полный stdout/stderr legendary текущей/последней установки (сбрасывается при запуске) |
| `requirements-cache.json` | `requirements::put_cached` | системные требования, ключ `store:id` → `{minimum, recommended, source}` |
| `sdl-<key>.json` | `components::refresh_components` | свежий ответ API SDL (`Fortnite`, `Ginger`) |
| `steam-store-owned.json` | `steam_store::save_cache` (через `steam_store_login`) | купленные игры Steam из внутреннего API: `{steam_id, fetched_epoch, games:[{appid,title,playtime}]}` |
| `epic-catalog-cache.json` | `auth::save_epic_catalog_cache` | названия карточек Epic, ключ `namespace|catalog_item_id` → строка или `null` (DLC) |
| `battlenet-web.json` | `battlenet::save_web_cache` (через `battlenet_login`) | `{account, games, raw}` из `account.battle.net/api/games-and-subs` |
| `playtime.json` | `playtime.rs` | самоучёт: `{tracked: {"store:id": секунды}, sessions: {"store:id": {started,last_seen,keyword}}}` |
| `profiles.json` | `profiles.rs` | `{profiles:[{id,nickname,telegram_id,created_epoch}], current}` |
| `library-cache.json` | (наследие) | `paths::cache_path()`; текущие кэши в отдельных файлах |

## Данные приложения Tauri: `~/.local/share/com.812web.glauncher` (`app_data_dir`, Linux)

- `steam-web/` — профиль окна входа Steam (`cookies` в формате Netscape; нужен `steamLoginSecure` на `store.steampowered.com`);
- `bnet-web/` — профиль окна входа Battle.net;
- `CacheStorage/`, `WebKitCache/`, `storage/`, `hsts-storage.sqlite`, `mediakeys/` — служебные данные WebKit.

## `~/.config/legendary` — каталог legendary (не наш, но мы пишем `user.json`)

- `user.json` — сессия Epic (`access_token`, `refresh_token`, `expires_at`, `displayName`, `account_id`), пишет
  `auth::write_legendary_session`; удаляется при `epic_logout`.
- `installed.json` — установленные игры (читает `EpicProvider::legendary_installed`);
- `config.ini` — настройки legendary, в т.ч. `[Fortnite] install_tags = ...` (сохраняется legendary при установке с `--install-tag`);
- `metadata/`, `manifests/`, `assets.json`, `entitlements.json`, `version.json`, `aliases.json`, `tmp/` — кэши legendary
  (`tmp/Fortnite.json` — кэш SDL самого legendary).

## Установленные игры

- Epic (legendary): `~/Games/<app_name>/` (например `~/Games/Fortnite`); незавершённая установка возобновляемая,
  частично скачанные файлы остаются до следующей установки.
- Steam: пути из `steamapps/libraryfolders.vdf` (лаунчер только читает `appmanifest_*.acf`/`localconfig.vdf`).
- Battle.net: `product.db` (Wine/Lutris/Proton/Windows) — лаунчер читает.
- Battle.net (наш, кнопка установки): `<downloads.install_dir | ~/Games>/Battle.net/`:
  `Battle.net-Setup.exe` (официальный установщик), `pfx/` — Wine-префикс (`drive_c/Program Files (x86)/Battle.net/`
  с `Battle.net.exe`, `Battle.net Launcher.exe`, `Battle.net.<build>/`; `drive_c/ProgramData/Battle.net/Agent/{product.db,Logs}`;
  `drive_c/users/steamuser/AppData/Roaming/Battle.net/Battle.net.config` с `Client.HardwareAcceleration="false"`,
  `AppData/Local/Battle.net/{Logs,BrowserCaches,Cache}`).

## Прочее

- `~/.steam/steam/steamapps/compatdata/*/pfx` — Proton-префиксы (поиск `product.db` Battle.net).
- `/tmp/leg-src/w/legendary` — распакованные исходники legendary 0.21.1 для справок (не часть проекта, можно удалить).
