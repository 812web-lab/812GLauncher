# bootstrap.rs, registry.rs, providers/mod.rs

## providers/mod.rs — контракт плагина

```rust
pub trait Provider: Send + Sync {
    fn store(&self) -> Store;
    fn status(&self, cfg: &Config) -> ProviderStatus;
    fn library(&self, cfg: &Config) -> Result<Vec<Game>, CoreError>;
    fn install(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError>;
    fn launch(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError>;
}
```
`pub mod steam; pub mod epic; pub mod battlenet;`. Новый магазин = новый файл, реализующий `Provider` (и вариант `Store`).

## registry.rs — реестр плагинов

`struct Launcher { pub config: Config, providers: Vec<Box<dyn Provider>> }`.
- `Launcher::new(config, http)` — создаёт только включённые плагины (`config.steam.enabled` и т.д.); выключенный
  плагин не создаётся вообще (тест `disabled_plugin_is_not_created`).
- `stores()`, `statuses()`, `provider(store)` (ошибка «магазин X отключён или не подключён»).
- `library() -> LibraryReport`: собирает игры всех плагинов; ошибка одного магазина не ломает остальные — идёт в
  `report.errors` («STEAM: ...»); сортировка: установленные первыми, затем по названию; в `extra["playtime_tracked_minutes"]`
  подставляется самоучтённое время из `playtime.json`.
- `game(store, id)`, `install(store, id)`, `launch(store, id)` — находят игру в библиотеке плагина (`find_game`,
  ошибка «игра X не найдена в библиотеке Y») и спрашивают действие у провайдера.
- `launch_direct(store, id)` — для `Store::Battlenet` прямой запуск exe игры без Battle.net и Steam
  (`battlenet_launcher::launch_direct_action`), для остальных магазинов = `launch`.

## bootstrap.rs — «как Steam: проверить окружение и докачать недостающее»

- `const LEGENDARY_FALLBACK_TAG = "0.21.1"` (если GitHub API недоступен, берётся этот релиз).
- `bin_dir()` = `data_dir()/bin`; `bundled_legendary_path()` = `data_dir()/bin/legendary` (на Windows .exe).
- `legendary_path(cfg) -> Option<PathBuf>`: `epic.legendary_bin` (если файл существует) → иначе бандл-путь (если скачан).
- `ensure_legendary(http) -> Result<PathBuf, CoreError>` — если файла нет: запрос GitHub releases (`legendary-gl/legendary`,
  ассет `legendary_linux_x86_64`/`legendary_windows_x86_64.zip`), скачивание (`get_bytes`), запись, `chmod 0o755` (Unix).
  Проверено: 3 093 622 байта, релиз 0.21.1.
- `struct Check { id, title, ok, fatal, detail }` — одна проверка preflight.
- `preflight(store, action, cfg, http) -> Vec<Check>` — перед установкой/запуском:
  - Epic: `epic-login` (есть вход Epic), `epic-engine` (есть legendary, при отсутствии пытается скачать), `epic-proton`
    (для запуска на Linux: Proton выбран/найден — не fatal? см. код; подсказка если пусто);
  - Steam: `steam-client` (найден ли клиент/библиотеки Steam);
  - Battle.net: `bnet-client` (найден ли клиент Battle.net / product.db; наш префикс `<база>/Battle.net/pfx` тоже учитывается);
  - проверки конкретного действия (`install`/`launch`).
- `failures_text(checks) -> Option<String>` — склеивает фатальные незавершённые проверки в текст ошибки; оболочка
  возвращает «Не готово: ...» до выполнения действия.

Правило: preflight вызывается **перед** `install`/`launch` в `run_action` (оболочка). Так лаунчер «ведёт себя как Steam»:
сам проверяет окружение и подтягивает недостающее (legendary).
