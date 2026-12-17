# components.rs — selective downloads Epic: компоненты и языки

Epic отдаёт для некоторых игр «selective downloads» (SDL): набор компонентов с тегами файлов. Legendary при установке
спрашивает выбор в консоли (`sdl_prompt`); мы спрашиваем в UI и передаём выбор флагами `--install-tag`.

## Источник данных

- `SDL_API = "https://api.legendary.gl/v1/sdl"` — тот же API, что использует legendary
  (`GET https://api.legendary.gl/v1/sdl/<key>.json`). `key` определяется по префиксу app_name (`sdl_key`):
  `Fortnite*` → `"Fortnite"`, `Ginger*` → `"Ginger"` (Cyberpunk 2077), иначе `None` (SDL нет).
- Формат ответа: JSON-словарь `id -> {name, description, tags}`; `__required` — обязательные файлы, остальные — опциональные.
  `parse_sdl_json(text) -> Vec<Component>`; обязательные ставятся первыми (`sort_by_key(!required)`).
- `struct Component { id, name, description, tags: Vec<String>, required: bool }`.
- `load_components(key)` — кэш `data_dir/sdl-<key>.json`, иначе встроенные копии; `refresh_components(http, key)` —
  свежий запрос к API + запись кэша, при ошибке сети откат на кэш/встроенные.
- Встроенные офлайн-копии: `FALLBACK_FORTNITE` (SDL v16: `__required` «Fortnite Core, Battle Royale, and Save the World»,
  38 тегов включая `FortniteBR`, `Langru`, пустой тег `""`; `epic_assets` и `high_assets` — 28/27 тегов с суффиксом
  `Optional`), `FALLBACK_GINGER` (10 языковых паков озвучки: `de, es, fr, it, ja, ko, pl, pt, ru, cn` → `voice_xx_xx`).
  Внимание: старые имена `stw`, `chunk0`, `chunk10` из исходников legendary неактуальны — runtime подтягивает SDL v16.

## Языки (`Language { id, name, tag }`)

У Fortnite языки — это теги `Lang*` внутри обязательных и опциональных компонентов:
`Langde` (de), `Langes419` (es419), `LangesES` (esES), `Langfr` (fr), `Langit` (it), `Langpl` (pl),
`Langru` (ru), `LangzhCN` (cn); в Optional-ассетах — `...Optional`. Английский — базовые файлы без тега (пустой тег `""`),
он есть всегда. `languages_for("Fortnite")` возвращает 8 языков; для других игр — пусто (у Cyberpunk языки — это сами
компоненты-паки).

## EpicOptions и команды

`struct EpicOptions { components: Vec<Component>, languages: Vec<Language> }`; `epic_options(app_name)`,
`refresh_options(http, app_name)` (используется Tauri-командой `epic_components(id)`), `epic_components(app_name)`,
`epic_install_args(app_name, selected, languages, base_path)` — четвёртый аргумент `base_path: Option<&str>`
(папка установки из `downloads.install_dir`): если непустой, перед именем игры добавляется `--base-path <dir>`
(и для игр без SDL, и для игр с SDL). `epic_install_action` и `EpicProvider::install` берут папку из
`cfg.downloads.install_dir`.

## Аргументы legendary

- Игра без SDL: `["install", "--yes", "--skip-sdl", app_name]`.
- Игра с SDL: `["install", "--yes", "--install-tag", "", "--install-tag", <required tags...>, "--install-tag", <теги выбранных
  опциональных>, app_name]` — флаг `--install-tag` повторяемый; пустой тег = файлы без тегов; дубликаты тегов убираются.
- `languages`: `None` — оставить все языки (как SDL по умолчанию); `Some(&["ru"])` — оставить только выбранные:
  теги `Lang*` и `Lang*Optional` невыбранных языков выбрасываются (и из обязательных, и из опциональных компонентов).
  `Some(&[])` = только английский (база). Неизвестные id компонентов игнорируются, `__required` в selected игнорируется.

Проверенные размеры (живые запуски legendary):
- Fortnite, только обязательные, все языки: Install size 44 355 MiB (43.3 ГБ), download 40 688 MiB, 55 732 чанка;
- + `high_assets`: 46 712.80 MiB / 43 898.29 MiB / 59 236 чанков;
- только `lang=ru`: 39 830.88 MiB / 37 058.34 MiB / 49 935 чанков (в `~/.config/legendary/config.ini` сохраняется `Langru`).

Тесты: состав Fortnite (3 компонента), покрытие всех `Lang*`-тегов списком языков, парсинг JSON, `--skip-sdl` для игры
без SDL, сборка тегов, фильтрация языков (один/два/пусто/None).
