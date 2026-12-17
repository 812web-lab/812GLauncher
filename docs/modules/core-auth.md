# auth.rs — авторизация и API магазинов

Утилиты без внешних крейтов: `base64_encode`/`base64_decode`, `percent_encode`/`percent_decode`,
`parse_query`, `now_epoch()`, `iso_utc(epoch)`.

## Steam OpenID 2.0

- `STEAM_OPENID_ENDPOINT = "https://steamcommunity.com/openid/login"`.
- `steam_login_url(return_to, realm)` — URL редиректа на Steam.
- `steam_id_from_claimed_id(claimed_id)` — достать SteamID64 из `.../id/<64-бит>/`.
- `steam_validate(http, params)` — POST `check_authentication` к Steam (параметры ответа + `openid.mode=check_authentication`),
  проверка `is_valid:true`, возвращает SteamID64.
- `steam_login(http, open, timeout)` — поднимает локальный HTTP-callback на `127.0.0.1:<порт>` (TcpListener),
  вызывает `open(&url)` (оболочка открывает URL в браузере), ждёт возврат с `openid.*`, валидирует и отдаёт SteamID64.
  Таймаут — общий (в оболочке ~180 с), при неудаче `CoreError`.
- `steam_persona(http, steam_id)` — ник из XML профиля Steam (`steamcommunity.com/profiles/<id>?xml=1`, тег `<steamID>`),
  `None` при ошибке (ник не критичен).

## Epic OAuth (authorization code, клиент legendary)

Константы: `EPIC_CLIENT_ID`, `EPIC_CLIENT_SECRET` (публичный клиент legendary), `EPIC_OAUTH_TOKEN`, `EPIC_ASSETS`
(launcher-public-service, Windows), `EPIC_CATALOG` (catalog-public-service, shared/namespace).

- `epic_login_url()` — `https://www.epicgames.com/id/api/redirect?clientId=...&responseType=code` (в браузере после входа
  JSON с `authorizationCode`).
- `struct EpicTokens { access_token, refresh_token, account_id, display_name, expires_in/expires_epoch ... }`,
  `EpicTokens::from_token_json`.
- `epic_exchange_code(http, code)`, `epic_refresh(http, refresh_token)` — обмен/обновление через OAuth token (Basic-авторизация
  client_id:client_secret).
- `apply_epic_tokens(cfg: &mut EpicConfig, t)` — переносит токены/срок в конфиг; `epic_refresh_if_needed(http, cfg)`
  — обновляет, если истёк/скоро истечёт (возвращает `true`, если обновили).
- `legendary_config_dir()` — `~/.config/legendary` (или по `XDG_CONFIG_HOME`/`LEGENDARY_CONFIG` если задан;
  уточняйте в коде при переносе на Windows).
- `write_legendary_session(cfg)` — пишет `user.json` legendary (`access_token`, `refresh_token`, `expires_at`,
  `displayName`, `account_id`, ...), чтобы CLI legendary работал без своего входа. Возвращает путь.

## API Epic для библиотеки

- `struct EpicAsset { app_name, namespace, catalog_item_id, ... }`, `parse_epic_assets(&[Value])`,
  `epic_assets(http, access_token)` — `GET .../launcher/api/public/assets/Windows?label=Live` с Bearer.
- Названия: `parse_catalog_title` (мягкий разбор), `parse_catalog_title_strict`, `epic_catalog_title(http, token, ns, id)`
  и пакетный `epic_catalog_titles_bulk(http, token, ns, &[id])` — `GET .../namespace/<ns>/bulk/items?id=..&id=..&country=US&locale=en-US&includeMainGameDetails=false`
  (пачки по 25 в провайдере). `None` в результате = DLC/не-игра.
- Кэш названий: `epic_catalog_cache_path()` = `data_dir/epic-catalog-cache.json`, ключ `"<namespace>|<catalog_item_id>"`
  → `Option<String>` (`null` = DLC, чтобы не спрашивать повторно), `load_epic_catalog_cache`, `save_epic_catalog_cache`.
  Благодаря пакетным запросам и кэшу библиотека Epic собирается ~0.5 с вместо десятков секунд.
