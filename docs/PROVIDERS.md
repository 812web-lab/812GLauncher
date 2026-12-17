# Провайдеры 812GLauncher: как устроен каждый магазин

Кратко о магазинах. Подробности по каждому модулю — в [modules/](modules/README.md), архитектура — в
[ARCHITECTURE.md](ARCHITECTURE.md).

## Общий контракт (`providers/mod.rs`)

```rust
pub trait Provider: Send + Sync {
    fn store(&self) -> Store;
    fn status(&self, cfg: &Config) -> ProviderStatus;
    fn library(&self, cfg: &Config) -> Result<Vec<Game>, CoreError>;
    fn install(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError>;
    fn launch(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError>;
}
```

Провайдеры возвращают `Action::{OpenUrl, Run, Manual}`, исполняет оболочка (`src-tauri`). Включение плагина — поле
`enabled` в его секции `config.toml`. Вход во все магазины — только через OAuth/OpenID, пароли в лаунчер не вводятся.

## Steam (`steam_store.rs`, `providers/steam.rs`)

- **Вход**: OpenID 2.0 (`auth::steam_login`) → SteamID64 и ник (`steam_persona`, XML профиля).
- **Купленные игры**: кнопка «ПОДТЯНУТЬ БИБЛИОТЕКУ STEAM». Окно входа `store.steampowered.com` (отдельный профиль WebKit
  `steam-web`, десктопный UA) → cookie `steamLoginSecure` из Netscape-файла → Rust-запрос внутреннего API магазина
  `https://store.steampowered.com/um/Player/GetOwnedGames/?input_protobuf_encoded=...` (protobuf, steamid — **varint**,
  не fixed64) → `steam-store-owned.json`. Как в Hydra Launcher, без ключа Web API. На аккаунте владельца: 454 игры.
- **Локальные игры**: `steamapps/libraryfolders.vdf` (все библиотеки) → `appmanifest_*.acf` (appid, name, installdir,
  SizeOnDisk); фильтр `is_tool_or_runtime` (Proton, Steam Linux Runtime, Steamworks Shared, античиты, SteamVR и т.п.).
- **Время в игре**: `playtime_forever` из API + `localconfig.vdf` (секция `Playtime`, значение в **минутах**).
- **Установка/запуск**: `steam://install/<appid>`, `steam://run/<appid>` (работает клиент Steam и его Proton).
  При запуске игры и `[steam] launch_silent = true` (настройка «НЕ ОТКРЫВАТЬ ОКНО STEAM ПРИ ЗАПУСКЕ ИГР», по умолчанию вкл.,
  Linux) оболочка сперва поднимает клиент скрыто (`steam -silent`) и ждёт готовности, затем шлёт `steam://run/<appid>`:
  проверено 15.12.2026 (`steam -silent` + `steam steam://run/1324780` → открывается только окно игры, окно Steam нет).
  Ограничение: `steam -silent steam://run/...` одной командой НЕ годится (окно Steam открывается), нужен двухшаговый запуск.

## Epic Games (`providers/epic.rs`, `auth.rs`, `components.rs`, `bootstrap.rs`)

- **Вход**: OAuth 2.0 authorization code (клиент legendary): `epic_login_url()` → пользователь вставляет
  `authorizationCode` → `epic_exchange_code` → токены в `config.toml` (обновление `epic_refresh_if_needed`, если до
  истечения < ~60 с) → `write_legendary_session` пишет `~/.config/legendary/user.json`, чтобы legendary работал без
  своего входа. Выход удаляет `user.json`.
- **Библиотека**: `GET launcher-public-service-prod06.ol.epicgames.com/launcher/api/public/assets/Windows?label=Live`
  (Bearer; `namespace=="ue"` пропускается) → названия из `catalog-public-service-prod06.../namespace/{ns}/bulk/items`
  пачками по 25, кэш `epic-catalog-cache.json` (аддоны = `null`, не показываются). Установленные — из
  `~/.config/legendary/installed.json`. Библиотека собирается ~0.5 с.
- **Установка/запуск**: CLI `legendary` (движок скачивается автоматически в `~/.config/812glauncher/bin/legendary`,
  релиз 0.21.1; `epic.legendary_bin` может переопределить). Установка: `legendary install --yes [флаги SDL] <app_name>`,
  запуск: `legendary launch <app_name> [--wine <Proton>]`.
- **Selective downloads (Fortnite, Cyberpunk)**: данные `https://api.legendary.gl/v1/sdl/<Fortnite|Ginger>.json`,
  кэш `sdl-<key>.json` + встроенная копия. Выбор компонентов и языков в UI → теги `--install-tag` (повторяемый, `""` =
  файлы без тегов/английский; выбранные языки оставляют свои `Lang*`/`Lang*Optional`). Без флагов legendary спрашивал бы
  в stdin → `EOFError` (stdin у нас `/dev/null`); для игр без SDL передаётся `--skip-sdl`.
- **Прогресс установки**: `installs.rs` парсит stdout/stderr legendary (`Install size`, `Download size`,
  `= Progress: N% ... ETA: HH:MM:SS`, `- Downloaded: X MiB`, `+ Download X MiB/s (raw)`, `+ Disk X MiB/s (write)`),
  пишет `installs.json` и лог `install-logs/epic_<id>.log`; лимит скорости — `SIGSTOP/SIGCONT` (Unix).
- **Системные требования**: `https://store-content.ak.epicgames.com/api/ru-RU/content/products/<slug из названия>`
  (`requirements.systems[Windows].details`), перевод полей; у нестандартных slug данных нет.
- **Proton**: выбранный в настройках Proton из Steam → `--wine <wine64|wine>`.

## Battle.net (`providers/battlenet.rs`)

- Официального API купленных лицензий нет.
- **Вход**: окно `https://account.battle.net/` (профиль `bnet-web`); после входа Rust запрашивает
  `https://account.battle.net/api/games-and-subs` с cookie → `battlenet-web.json` (`{account, games, raw}`) и
  `battlenet.account`. `parse_games_and_subs` гибко ищет поля названия/кода; `battlenet_title` даёт имена известных кодов.
- **WoW-режимы**: один WoW-аккаунт = три карточки: `WoW` (розничный, сейчас Midnight), `WoWF` (WoW: Forever),
  `WoWC` (WoW Classic); запуск `battlenet://WoWF` и т.п. Доступ к Forever и Classic даёт подписка WoW; статус
  показывает подписку из `api/subs` («неактивна (истекла 2026-06-25)» / «активна до…») и имя аккаунта из `api/user`.
  Аккаунтный API не отдаёт список лицензий остальных игр (D4, OW2, SC2...), поэтому они появляются только из `product.db`.
- **Установленные**: `product.db` агента Battle.net (Windows/Wine/Lutris/Proton, автопоиск `paths::battlenet_product_dbs()`
  или `battlenet.product_db`), собственный минимальный protobuf-разбор (`parse_product_db`, схема как в Lutris).
- **Свой лаунчер без Steam** (`battlenet_launcher.rs`, подробно в `modules/core-battlenet-launcher.md`):
  кнопка «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET» в настройках скачивает официальный установщик
  (`battle.net/download/getInstallerForGame?os=win&version=LIVE&gameProgram=BATTLENET_APP`) в
  `<downloads.install_dir | ~/Games>/Battle.net/Battle.net-Setup.exe` и запускает его через скрипт `proton run`
  с `STEAM_COMPAT_DATA_PATH=<база>/Battle.net` (префикс `pfx`), `STEAM_COMPAT_CLIENT_INSTALL_PATH=<корень Steam>`,
  `WINEDLLOVERRIDES=locationapi=d`, args `--lang=ruRU --installpath="C:\Program Files (x86)\Battle.net"`.
  Голый `wine` из Proton не годится: 32-битный `Agent.exe` не стартует → BLZBNTBTS0000005C.
  Если в настройках выбран `Proton - Experimental`, для Battle.net берётся стабильный Proton (`pick_battlenet_proton`).
- **Отрисовка UI Battle.net**: на KDE Wayland + NVIDIA CEF с аппаратным рендером оставляет окно входа чёрным
  (и с `--in-process-gpu`, и без); решение — `Battle.net.exe --disable-gpu` + `Client.HardwareAcceleration="false"`
  в `users/steamuser/AppData/Roaming/Battle.net/Battle.net.config` (`ensure_software_rendering`, пишется и перед установщиком).
  `Battle.net Launcher.exe` — шим; запускаем `Battle.net.exe` (Chromium-оболочка).
- **Кнопки Battle.net-игр**: «ИГРАТЬ БЕЗ BATTLE.NET» (`launch_direct`) — прямой запуск exe игры через `proton run` в префиксе
  игры (WoW: `_retail_/Wow.exe`, `_forever_/Wow.exe`, `_classic_/`/`_classic_era_/`; также Hearthstone, Diablo IV/III/II,
  Overwatch, SC2, WC3, Heroes), путь из `product.db` (`C:/...` → `<pfx>/drive_c/...`), экономит ~5-6 ГБ RAM;
  «ИГРАТЬ ЧЕРЕЗ BATTLE.NET» / «УСТАНОВИТЬ» — `Battle.net.exe --disable-gpu --exec=launch <код>` (клиент ставит/обновляет
  и запускает игру). Кнопки «ОТКРЫТЬ BATTLE.NET» (`--disable-gpu`) и «ЗАКРЫТЬ BATTLE.NET» (`wineserver -k`) — в настройках.
- **Fallback**: если Battle.net не установлен, `BattlenetProvider::install/launch` возвращают `OpenUrl { battlenet://<код> }`.
  Прямого NGDP/TACT-загрузчика нет.

## Proton (`proton.rs`)

- `discover(cfg)` — сборки в `steamapps/common/Proton*` и `compatibilitytools.d/*` по всем библиотекам Steam
  (`libraryfolders.vdf`), дубликаты по каноническому пути убираются. `ProtonTool { name, dir, script, wine, source }`.
- `resolve_wine(cfg)` — wine выбранной сборки (`files/bin/wine64`/`files/bin/wine`/`dist/bin/wine64`/`dist/bin/wine`);
  `proton.enabled` + `proton.tool` (имя из списка). Используется для Epic (`legendary launch --wine`).
- Battle.net и его прямой запуск (`battlenet_launcher.rs`) используют не wine-бинарник, а скрипт `proton run`
  выбранной сборки (с заменой Experimental на стабильный Proton для Battle.net).
- Steam-игры запускаются через клиент Steam со своим Proton. Проверка: `glctl protons`, настройки → PROTON.

## Системные требования (`requirements.rs`)

- Steam: `https://store.steampowered.com/api/appdetails?appids=<id>&l=russian&cc=ru` → `pc_requirements.minimum/recommended`
  (HTML чистится в список `- ОС: ...`; рекомендуемых может не быть).
- Epic: store-content API по slug из названия (см. выше).
- Battle.net: данных нет. Кэш: `requirements-cache.json`. В карточке — блок «СИСТЕМНЫЕ ТРЕБОВАНИЯ» (ленивая загрузка).

## Что можно добавить дальше

- Дополнительные магазины (GOG через gogdl/GOG API с Galaxy-токеном) как новые плагины `Provider`.
- Windows-лимит скорости загрузки; выбор языка озвучки Cyberpunk (сейчас языки — это компоненты-паки).
- Telegram-вход в профили (зарезервировано поле `telegram_id`).
- Прямой загрузчик Battle.net (NGDP/TACT) вместо клиента Battle.net (сейчас игры Battle.net ставятся через сам клиент).
