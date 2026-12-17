# Ядро: lib.rs, error.rs, model.rs

## lib.rs (`crates/core/src/lib.rs`)

Объявляет публичные модули ядра: `auth`, `battlenet_launcher`, `bootstrap`, `components`, `config`, `error`, `installs`,
`model`, `net`, `paths`, `playtime`, `profiles`, `protobuf`, `steam_store`, `proton`, `providers`, `registry`,
`requirements`, `vdf`. Реэкспорт: `Config`, `CoreError`, `Action`, `Game`,
`LibraryReport`, `LibrarySource`, `ProviderStatus`, `StatusState`, `Store`, `HttpClient`, `UreqClient`,
`CommandRunner`, `SystemCommandRunner`, `Launcher`.

В `#[cfg(test)]` есть общий `pub(crate) static TEST_ENV_LOCK: Mutex<()>` — тесты, меняющие
`812GLAUNCHER_HOME`, берут этот замок, чтобы не мешать друг другу (тесты в одном процессе идут параллельно).

## error.rs

`pub struct CoreError(pub String)`. Конструктор `CoreError::new(msg)`. `Display`, `std::error::Error`,
`From<std::io::Error>`, `From<serde_json::Error>`, `From<toml::de::Error>`, `From<toml::ser::Error>` — поэтому
в ядре удобно `?` на I/O, JSON и TOML.

## model.rs — общие типы

- `enum Store { Steam, Epic, Battlenet }` (`#[serde(rename_all="lowercase")]`). `Store::id()` → `"steam" | "epic" | "battlenet"`,
  `title()` → `"STEAM" | "EPIC GAMES" | "BATTLE.NET"`, `parse()` принимает `steam`, `epic|egs|epicgames`,
  `battlenet|bnet|battle.net|blizzard`. Добавление магазина = новый вариант + провайдер в `providers/`.
- `enum LibrarySource { Account, Local }` (откуда игра в библиотеке: из аккаунта магазина или найдена на диске).
- `struct Game { store, id, title, installed: bool, install_path: Option<String>, size_bytes: Option<u64>,
  source: Option<LibrarySource>, extra: serde_json::Value }`. `Game::new(store, id, title)` — остальное по умолчанию.
  В `extra` провайдеры кладут свои данные: минуты в игре (Steam), `version`, `namespace/catalog_item_id` (Epic),
  `product_code` (Battle.net), `playtime_tracked_minutes` (добавляет `Launcher::library`).
- `enum Action` (`#[serde(tag="kind", rename_all="snake_case")]`): `OpenUrl { url }` (схемы `steam://`, `battlenet://`),
  `Run { program, args }` (запуск процесса, в т.ч. legendary), `Manual { instructions, url: Option<String> }`.
  Ядро само ничего не запускает — только описывает действие, исполняет оболочка.
- `enum StatusState { Ready, NotConfigured, NeedsAuth, Error }`.
- `struct ProviderStatus { store, state, message, hint: Option<String> }`, `ProviderStatus::new(store, state, msg)`,
  `.with_hint(text)`.
- `struct LibraryReport { games: Vec<Game>, statuses: Vec<ProviderStatus>, errors: Vec<String> }` — результат
  `Launcher::library()`.
