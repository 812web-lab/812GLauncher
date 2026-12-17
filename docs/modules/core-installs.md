# installs.rs — прогресс установок, лог и лимит скорости

Состояние установок хранится в `data_dir/installs.json` (ключ `"<store>:<id>"`, например `epic:Fortnite`),
UI опрашивает его командой `install_states` (во время активной установки — примерно раз в 1.2 с).

## struct InstallState

`store, id, title, state, percent: f32, message, install_size_mb, download_size_mb, downloaded_mb,
download_speed_mbps, disk_write_mbps, eta, speed_limit_mbps, updated`. `active()` = state ∈ {starting, downloading,
installing}. `state`: `starting` → `downloading` (percent < 99.9) → `installing` (>= 99.9) → `done` | `error`.

API: `path()`, `load() -> BTreeMap`, `set(st)`, `all() -> Vec<InstallState>`, `key(store, id)`, `parse_percent(line)`.

## Разбор вывода legendary (`apply_line`)

Legendary (менеджер multi-process) печатает в stderr раз в секунду строки вида:

    [cli] INFO: Install size: 44355.57 MiB
    [cli] INFO: Download size: 40688.16 MiB (Compression savings: 7.8%)
    [DLManager] INFO: = Progress: 0.19% (111/59236), Running for 00:00:12, ETA: 01:46:49
    [DLManager] INFO:  - Downloaded: 85.13 MiB, Written: 61.48 MiB
    [DLManager] INFO:  + Download	- 7.34 MiB/s (raw) / 8.00 MiB/s (decompressed)
    [DLManager] INFO:  + Disk	- 19.99 MiB/s (write) / 0.00 MiB/s (read)

`apply_line` вытаскивает: `Install size` → `install_size_mb`, `Download size` → `download_size_mb`, `Progress:` →
`percent` + `ETA: HH:MM:SS` → `eta`, `Downloaded:` → `downloaded_mb`, `+ Download` → первое число MiB/s (`download_speed_mbps`),
`+ Disk` → первое число MiB/s (`disk_write_mbps`). Изменение → `updated = now_epoch()`, `message` = строка (до 200 симв.).

## spawn_task, пауза и отмена (15.12.2026)

- `spawn_task(store, id, title, kind, program, args, speed_limit_mbps)` — фоновая задача legendary: `kind` = `install` | `verify` |
  `uninstall`; `spawn_install(...)` = `spawn_task(..., "install", ...)`. В `InstallState` добавлены `kind`, `pid`, `paused`;
  активные состояния: starting/downloading/installing/verifying; `cancelled` — отменённая задача (поток-ожидатель её не перезаписывает).
  PID legendary пишется в состояние сразу после старта.
- `pause(key)` / `resume(key)` / `cancel(key)` — SIGSTOP / SIGCONT / SIGTERM процессу legendary (в cancel сначала CONT, если была пауза;
  на Windows — taskkill /T /F). Контроллер лимита скорости пропускает состояние `paused`; `apply_line` понимает строки verifying.
  Сообщение в `done` зависит от kind: «установлено» / «удалено» / «проверка завершена».
- Тест: `cancel_marks_task_cancelled_and_kills_process`.

## spawn_install

`pub fn spawn_install(store, id, title, program, args, speed_limit_mbps) -> Result<u32, CoreError>`:
1. Пишет стартовое состояние (`starting`, «подготовка установки...»).
2. Запускает процесс с `stdin = null`, `stdout/stderr = pipe` (например `legendary install --yes --skip-sdl Fortnite`).
3. Все строки stdout/stderr пишутся в лог-файл `install_log_path(store, id)` =
   `data_dir/install-logs/<store>_<id>.log` (сбрасывается при каждом запуске; не-ascii символы id → `_`) и
   прогоняются через `update_line` (обновляет состояние в installs.json). Последние 40 строк stderr помнятся.
4. Фоновый поток ждёт процесс: при коде 0 → `done`, 100%, «установлено»; иначе `error` с «код N: <последняя непустая
   строка stderr>» (или «сигнал»). Скорости/ETA обнуляются.
5. Возвращает PID.

## Ограничение скорости (Unix)

У legendary нет своего лимита скорости (`install --help`, исходники). В `spawn_install`, если `speed_limit_mbps > 0.5`,
запускается поток-контроллер: раз в 400 мс берёт `downloaded_mb` из installs.json, считает скорость
`(dl - last_dl)/dt`; если `rate > limit*1.05`:
`frac = clamp(1 - limit/rate, 0.05, 0.75)`, пауза `0.4s * frac`; процессу шлётся `kill -STOP <pid>`, затем через паузу
`kill -CONT <pid>` (через `Command::new("kill")`). Средняя скорость прижимается к лимиту (±5-10%, шаг легендари 1 с).
На не-Unix (Windows) лимит игнорируется. Настройка: `[downloads] speed_limit_mbps` в `config.toml`, поле
«ОГРАНИЧЕНИЕ СКОРОСТИ ЗАГРУЗКИ» в настройках UI.

Тесты: `parse_percent`, `apply_line` на реальных строках, круговой рейс installs.json, `spawn_install_tracks_progress_and_finishes`
(запускает `sh -c` с эхо-строками легендари и проверяет downloading→done).
