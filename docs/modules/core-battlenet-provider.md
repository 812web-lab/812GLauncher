# providers/battlenet.rs — плагин Battle.net

Battle.net не отдаёт официального API купленных игр, поэтому два источника:

1. **Веб-сессия аккаунта** (основной для «купленных»): окно входа Tauri (`battlenet_login` в `tauri-main.md`) открывает
   `https://account.battle.net/`, после входа Rust запрашивает `https://account.battle.net/api/games-and-subs` с cookie
   сессии, результат кэшируется в `data_dir/battlenet-web.json`.
   - `struct WebGame { code, title }`, `struct WebCache { account, games, subscriptions: Vec<SubInfo>, raw }`
  (`SubInfo { title, product, status, expires_ms }`, `SubInfo::active(now_secs)`).
- **Режимы WoW.** Один игровой аккаунт WoW даёт три продукта-карточки (шорткаты Battle.net):
  `WoW` (розничный, «World of Warcraft: Midnight»), `WoWF` («World of Warcraft: Forever»), `WoWC` («World of Warcraft Classic»).
  `expand_wow_modes` раскладывает WoW-аккаунт на недостающие режимы; `product_code_for` различает их по названию
  (forever → WoWF, classic/era/season → WoWC, иначе WoW). Коды продуктов (`WoWF`, `WoWC`, `WoW`) уходят в `--exec=launch <код>` нашего Battle.net
  (а без него — в `battlenet://<код>`). Доступ к Forever и Classic даёт подписка WoW.
- **Имя аккаунта и подписка.** `parse_user_tag(json)` — battleTag из `account.battle.net/api/user`
  (`{"battleTag":{"name":"GodDan","code":"21131"}}` → `GodDan#21131`); `parse_subscriptions(json)` — из
  `account.battle.net/api/subs` (`accountSubscriptions[]`: `localizedGameTitle`, `localizedSubscriptionProductName`,
  `subscriptionStatus`, `expires` ms); `subscription_note(&subs)` → «World of Warcraft: Subscription - 1 Month
  неактивна (истекла 2026-06-25)» или «активна до YYYY-MM-DD». Статус провайдера: «Аккаунт Battle.net подключён:
  GodDan#21131. Игр в аккаунте: N. Подписка: ...»; имя берётся из `battlenet.account` или из веб-кэша.
  В оболочке `battlenet_login` после `games-and-subs` с тем же cookie запрашивает `/api/user` и `/api/subs` и кладёт
  их в кэш; `refresh_battlenet_web(app)` (троттлинг 5 с) обновляет account/подписки при `statuses`/`library`
  без повторного входа (продлил подписку → «Обновить» → статус «активна»). `load_web_cache()` при каждом чтении
  перепаривает `raw` актуальным парсером и сохраняет, если игры изменились (авто-миграция старых кэшей).
   - `web_cache_path()`, `load_web_cache()`, `save_web_cache(&cache)`.
   - `parse_games_and_subs(json) -> Vec<WebGame>` — разбор JSON. Реальный формат ответа (проверено 15.12.2026):
     `{"gameAccounts":[{"titleId":5730135,"localizedGameName":"World of Warcraft®: World of Warcraft®: Midnight™",
     "gameAccountName":"WoW1","gameAccountUniqueId":{...},"gameAccountRegion":"EU",
     "regionalGameFranchiseIconFilename":"world-of-warcraft.svg","gameAccountStatus":"Inactive","displayOrder":1}, ...]}`.
     Разбор идёт по массиву `gameAccounts`: сортировка по `displayOrder`, `clean_bt_title` убирает ®/™/© и дубль
     префикса («World of Warcraft®: World of Warcraft®: Midnight™» → «World of Warcraft: Midnight»),
     `product_code_for(title, icon, account_name, title_id)` даёт код продукта по значку франшизы
     (`world-of-warcraft.svg`→`WoW`, `hearthstone.svg`→`WTCG`, `overwatch*`→`Pro`, `diablo-iv`→`Fen`, `diablo-iii`→`D3`,
     `diablo-ii`→`OSI`, `heroes`→`Hero`, `starcraft-ii`→`S2`, `starcraft`→`S1`, `warcraft-iii`→`W3`, `destiny`→`DST2`),
     затем по названию, затем фолбэк (gameAccountName / titleId / слаг названия). Дубликаты кодов (WoW retail и Classic)
     схлопываются в одну игру с кодом `WoW`. Если `gameAccounts` нет — прежний гибкий поиск объектов с ключами
     названия (`title`, `name`, `productTitle`, `displayName`, `gameName`, `localizedName`, `localizedGameName`)
     и кода (`productCode`, `product`, `code`, `gameCode`, `productId`, `id`, `uid`, `slug`).
   - `load_web_cache()` умеет **авто-починку**: если в `battlenet-web.json` `games` пуст, а `raw` есть — заново парсит
     `raw`, сохраняет игры в файл (старый кэш лечится без повторного входа).
   - Ошибка тоста «Battle.net ответил (N байт), но список игр не распознан» возникала именно из-за старого парсера:
     ответ `games-and-subs` содержит `gameAccounts`/`localizedGameName`, а не `name`/`productCode`. Исправлено 15.12.2026
     (49 тестов ядра).
   - `battlenet_title(product_code, uid)` — человекочитаемое имя для известных кодов (фолбэк — код).
2. **`product.db`** (установленные игры): бинарный файл агента Battle.net (`C:\ProgramData\Battle.net\Agent\product.db`),
   кандидаты путей — `paths::battlenet_product_dbs()`, либо `battlenet.product_db` из конфига.
   `parse_product_db(bytes) -> Vec<Game>` — разбор записей (uid, product code, имя), `installed=true`.

`BattlenetProvider::db_path(cfg)` — `battlenet.product_db` из конфига, иначе наш префикс
(`<база>/Battle.net/pfx/drive_c/ProgramData/Battle.net/Agent/product.db`), иначе автопоиск `paths::battlenet_product_dbs()`.
`library(cfg)` объединяет игры из веб-кэша
(`source=Account`, `extra.product_code`) и локального product.db; `status` — `Ready` при наличии веб-кэша/аккаунта.

Установка и запуск: если Battle.net установлен кнопкой в настройках (наш префикс, см. `core-battlenet-launcher.md`),
то `Battle.net.exe --disable-gpu --exec=launch <product_code>` через `proton run` (и `ensure_software_rendering` для
`Battle.net.config`); иначе откат на `Action::OpenUrl { url: "battlenet://<product_code>" }`. `product_code_of(game)`
берёт `extra.product_code`, иначе `game.id`. Отдельно `Launcher::launch_direct(Store::Battlenet, id)` — прямой запуск
exe игры через `proton run` без Battle.net и Steam (см. `battlenet_launcher.rs`). Прямого NGDP/TACT-загрузчика нет:
игру ставит/обновляет клиент Battle.net.
