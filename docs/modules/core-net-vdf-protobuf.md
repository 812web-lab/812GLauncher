# net.rs, vdf.rs, protobuf.rs

## net.rs — HTTP и запуск команд

- `trait HttpClient: Send + Sync`:
  - `get(&self, url) -> Result<String, CoreError>` (обязательный);
  - `get_with_bearer(url, bearer)` — по умолчанию через заголовок? (реализация по умолчанию идёт через `get_bytes`/переопределяется; `UreqClient` шлёт `Authorization: Bearer <token>`);
  - `get_bytes(url)`;
  - `get_bytes_with_cookie(url, cookie)` — для внутренних API Steam/Battle.net (заголовок `Cookie`).
  Трейт позволяет подменять сеть в тестах (моки `MockEpic`, `NoHttp` и др.).
- `struct UreqClient` — боевая реализация на крейте `ureq`, таймаут 25 с (`const TIMEOUT`), UA браузера Chrome.
  HTTP-статус не 2xx → `CoreError` с кодом и телом (в разумном объёме).
- `struct CommandOutput { status: i32?/bool, stdout: String, stderr: String }` (см. структуру в файле),
  `trait CommandRunner { run(program, args) }`, `struct SystemCommandRunner` — `std::process::Command`.
  Используется для вызовов `legendary`/системных команд из ядра и в тестах с моками.

## vdf.rs — парсер Valve Data Format

`enum Vdf { Str(String), List(Vec<(String, Vdf)>) }` (порядок ключей сохраняется). `vdf::parse(&str)` —
рекурсивный разбор `"key" "value"` и блоков `"key" { ... }` с поддержкой комментариев `//`, строк в кавычках с
экранированием. Методы: `get(key) -> Option<&Vdf>`, `as_str() -> Option<&str>`, `entries() -> &[(String, Vdf)]`.
Применение: `appmanifest_*.acf`, `libraryfolders.vdf`, `localconfig.vdf` (Steam).

## protobuf.rs — минимальный декодер/кодер

Читает protobuf без крейтов: `enum PbValue<'a> { Varint(u64), Bytes(&'a [u8]), Fixed32(u32), Fixed64(u64) }` (имена
вариантов уточняйте в файле), `fields(data) -> Vec<(номер_поля, PbValue)>`, помощники
`bytes_field(fields, num)`, `varint_field(fields, num)`, `str_field(fields, num)`. Ручная сборка запроса для
Steam `Player/GetOwnedGames` — в `steam_store.rs` (`encode_request`).
