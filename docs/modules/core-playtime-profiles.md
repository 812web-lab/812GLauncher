# playtime.rs и profiles.rs

## playtime.rs — самоучёт игрового времени

Нужен для магазинов, которые не отдают время в игре (Epic, Battle.net), и для Steam как дополнение.
Хранилище: `data_dir/playtime.json` (`path()`), `load()`, `save()`.

- `struct PlaytimeData { tracked: BTreeMap<"store:id", u64 секунды>, sessions: BTreeMap<"store:id", Session> }`.
- `struct Session { started, last_seen, keyword }`.
- `GRACE_SECONDS = 25` — после исчезновения процесса сессия ещё живёт (пауза загрузки/зависание);
  `MIN_SESSION_SECONDS = 10` — слишком короткие сессии не учитываются.
- `keyword_for(install_path, title) -> String` — поисковое слово для поиска процесса игры (часть пути установки или
  название, в нижнем регистре).
- `session_start(key, keyword, now)` — открыть/обновить сессию (вызывается оболочкой при запуске игры).
- `tick_with(now, alive: impl Fn(&str) -> bool) -> Vec<(String, u64)>` — пройти по сессиям: если процесс с ключевым словом
  жив (или прошло < GRACE_SECONDS с last_seen) — продлить; иначе закрыть и начислить секунды в `tracked` (если сессия
  ≥ MIN_SESSION_SECONDS). Возвращает закрытые сессии.
- `tick_now()` — то же с реальной проверкой процессов (`process_alive(keyword)`; Linux — просмотр `/proc/*/cmdline`,
  Windows — `tasklist`).
- `tracked_minutes(data, key) -> Option<u64>` — накопленные минуты (tracked + текущая активная сессия? см. код; в
  `Launcher::library` результат кладётся в `extra["playtime_tracked_minutes"]`).

Оболочка Tauri запускает фоновый поток: раз в 15 секунд `playtime::tick_now()` (`main()` в `src-tauri/src/main.rs`).

## profiles.rs — локальные профили

Хранилище: `data_dir/profiles.json` (`path()`), `load()`, `save()`.

- `struct Profile { id, nickname, telegram_id: Option<String>, created_epoch }`.
- `struct ProfilesData { profiles: Vec<Profile>, current: Option<String> }` — `current` = id активного профиля.
- `validate_nickname(raw) -> Result<String, CoreError>` — нормализация и проверка длины/символов (ошибки — понятным текстом).
- `register(raw_nickname)` — создать профиль (id = случайный/по времени), сделать текущим, сохранить.
- `switch(id)` — выбрать существующий профиль текущим; `logout()` — снять `current`; `current(data) -> Option<Profile>`.
- Регистрация через Telegram OAuth **не реализована** — поле `telegram_id` и модуль зарезервированы (в комментарии:
  «вход через Telegram (OAuth) добавляется отдельно»). UI: экран ПРОФИЛЬ (список, регистрация ника, переключение, выход).
