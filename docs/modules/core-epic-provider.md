# providers/epic.rs — плагин Epic Games

`EpicProvider::new(http: Arc<dyn HttpClient>)`.

- `EpicProvider::bin(cfg)` — путь к legendary: `bootstrap::legendary_path(cfg)` → `epic.legendary_bin` из конфига,
  иначе `~/.config/812glauncher/bin/legendary`.
- `legendary_installed()` — читает `~/.config/legendary/installed.json` (app_name → install_path, install_size,
  version) для отметки установленных игр.

### status(cfg)
Нет `access_token` → `NotConfigured` («Вход через Epic не выполнен», подсказка «Нажмите „ВОЙТИ ЧЕРЕЗ EPIC“»).
Иначе `Ready`: «Вход выполнен: <display_name>. Купленные игры подтягиваются».

### library(cfg)
1. `auth::epic_assets(http, token)` — список ассетов Windows (app_name, namespace, catalog_item_id).
2. Названия: кэш `epic-catalog-cache.json`; недостающие — `epic_catalog_titles_bulk` пачками по 25, при ошибке пакета —
   по одной (`epic_catalog_title`), успешные сохраняются. `None`/не найдено → пропуск (DLC/аддоны не показываются).
3. `Game::new(Store::Epic, app_name, title)`, `source=Account`, `extra={namespace, catalog_item_id}`,
   для установленных — `installed=true`, `install_path`, `size_bytes`, `extra.version`.
4. Сортировка по названию.

### install / epic_install_action
- `Provider::install` — `epic_install_action(cfg, game.id, None, None)`: для игр с SDL (Fortnite/Cyberpunk) это
  обязательные компоненты + все языки (см. `core-components.md`), для остальных `install --yes --skip-sdl <id>`.
- `pub fn epic_install_action(cfg, game_id, selected: Option<&[String]>, languages: Option<&[String]>) -> Action` —
  действие `Action::Run { program: legendary, args: components::epic_install_args(game_id, selected, languages) }`.
  Выбор компонентов/языков приходит из UI через команду `install_game(..., components, languages)`.
- Без `--skip-sdl`/`--install-tag` legendary для Fortnite вызывает `input()` в `sdl_prompt`, а stdin у нас `/dev/null`
  → `EOFError: EOF when reading a line` (именно так выглядела ошибка «код 1: EOFError»). Передача `--install-tag`
  отключает опрос.

### launch
На Linux: если `proton::resolve_wine(cfg)` вернул wine (выбранный Proton в настройках) → `legendary launch <id> --wine <wine>`.
Иначе `legendary launch <id>`. Установку и запуск Epic выполняет legendary как отдельный процесс (движок скачивается
`bootstrap::ensure_legendary`).

Живые факты: библиотека Epic Мирослава — 67 игр; `legendary 0.21.1`; установка идёт в `~/Games/<app_name>`.
