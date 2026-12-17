# details.rs — детали игры и ProtonDB

Для карточки игры в UI (`game_details` в оболочке).

- `GameDetails { description, release_date, developers, publishers, genres, protondb }` (все строки).
- `steam_details(http, appid, locale)` — один запрос `https://store.steampowered.com/api/appdetails?appids=<id>&l=russian&cc=ru`
  (поля `short_description`, `release_date.date`, `developers`, `publishers`, `genres[].description`) и затем
  `https://www.protondb.com/api/v1/reports/summaries/<appid>.json` → `protondb` (`platinum|gold|silver|bronze|borked|pending`;
  ошибка ProtonDB не критична). `parse_steam_details`, `parse_protondb`.
- Epic и Battle.net: API деталей не используется, возвращается пустой `GameDetails` (в UI строки не показываются).
- Кэш: `data_dir/details-cache.json`, ключ `store:id` (`get_cached`, `put_cached`); Tauri-команда кэширует только Steam.
- В карточке UI: описание `.game-desc`, строки `ДАТА ВЫХОДА`, `РАЗРАБОТЧИК`, `ИЗДАТЕЛЬ`, `ЖАНРЫ`, `PROTONDB`
  (ПЛАТИНА/ЗОЛОТО/СЕРЕБРО/БРОНЗА/НЕ ЗАПУСКАЕТСЯ/МАЛО ОТЧЁТОВ).

Тест: `parses_steam_details_and_protondb`.
