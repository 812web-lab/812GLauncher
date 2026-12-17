# requirements.rs — системные требования из магазинов

`struct Requirements { minimum: String, recommended: String, source: String }` (`source`: `steam`/`epic`/`battlenet`;
пустой = данных нет). `Requirements::empty(source)`, `has_data()`. Кэш: `data_dir/requirements-cache.json`
(ключ `"<store>:<id>"` → `Requirements`), `load_cache()`, `get_cached(key)`, `put_cached(key, &r)`.

## Steam

`GET https://store.steampowered.com/api/appdetails?appids=<appid>&l=russian&cc=ru` →
`{ "<appid>": { success, data: { pc_requirements: { minimum, recommended } } } }`. У части игр `pc_requirements` —
пустой массив или нет `recommended`; бывает только минимум (например CS2, appid 620). `parse_steam_requirements(appid, body)`,
`steam_requirements(http, appid, locale)`.

## Epic Games

Slug берётся из названия: `epic_slug(title)` — нижний регистр, апострофы (`'`, `’`, `` ` ``) выбрасываются,
остальные не-ASCII-буквы/знаки → дефис (например `The Evil Within 2` → `the-evil-within-2`,
`DEATH STRANDING: Director's Cut` → `death-stranding-directors-cut`).
`GET https://store-content.ak.epicgames.com/api/ru-RU/content/products/<slug>` →
`pages[].data.requirements.systems[]`, берётся система `systemType == "Windows"` (иначе первая, начинающаяся с Windows),
`details[]` = `{title, minimum, recommended}`. `parse_epic_requirements(body)`. Поля переводятся:
OS→«ОС», Processor→«Процессор», Memory→«Оперативная память», Storage→«Место на диске», Graphics→«Видеокарта»,
Network→«Сеть», Sound Card→«Звуковая карта». Строки ответа: `"- ОС: Windows 10 64-bit"`. 404 → данных нет.
Ограничение: у игр с нестандартным slug (часть саундтреков/DLC) данных не будет. GraphQL магазина Epic без csrf
отвечает 403, поэтому не используется.

## Battle.net

Требований не отдаёт — `Requirements::empty("battlenet")`, UI показывает «BATTLE.NET не отдаёт системные требования через API».

## Очистка HTML

`clean_html(raw)`: `<br>`, `</li>`, `</p>`, `</div>`, `</tr>` → перевод строки; теги вырезаются; декодируются сущности
(`&nbsp; &amp; &lt; &gt; &quot; &#39; &apos;` и числовые `&#123;`); пустые строки убираются; строки-шапки
(«Минимальные:», «Рекомендуемые:», «Minimum» и т.п.) отбрасываются; каждая строка → `"- " + текст`.

Живьём: Steam 620 — только минимум (7 строк); Epic «Limbo» — минимум и рекомендуемые. Tauri-команда `game_requirements`
(кэширует результат), `glctl reqs <steam|epic> <id> [title]`.
