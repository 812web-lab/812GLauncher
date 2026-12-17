# core-update: автообновление лаунчера

## Назначение
Проверка и скачивание обновлений 812GLauncher из публичного репозитория релизов. Исходники остаются в
приватном `812web-lab/812GLauncher`; в публичном `812web-lab/812GLauncher-releases` только бинарники.

## Файл
- `crates/core/src/update.rs` (`pub mod update;` в `lib.rs`).
- Зависимость `sha2 = "0.10"` для проверки SHA-256.

## Константы
- `RELEASES_REPO = "812web-lab/812GLauncher-releases"`.
- `MANIFEST_URL = "https://github.com/812web-lab/812GLauncher-releases/releases/latest/download/latest.json"`.

## Формат latest.json
```json
{
  "version": "0.1.2",
  "notes": "Что нового",
  "pub_date": "2026-12-17T10:00:00Z",
  "assets": {
    "linux_appimage": {"name": "812GLauncher_0.1.2_amd64.AppImage", "url": "...", "sha256": "..."},
    "windows_exe": {"name": "812GLauncher_0.1.2_x64-setup.exe", "url": "...", "sha256": "..."}
  }
}
```

## Публичные функции и типы
- `UpdateAsset { name, url, sha256 }`, `UpdateManifest`, `UpdateCheck { current_version, latest_version, available, notes, pub_date, asset }`.
- `is_newer(latest, current) -> bool`: числовое сравнение версий, `v`-префикс и суффикс после нецифрового символа игнорируются.
- `version_parts` (приватная), `current_platform() -> "linux" | "windows"`, `select_asset(&manifest, platform)`.
- `check_update(current_version, platform, http: &dyn HttpClient) -> Result<UpdateCheck, CoreError>`:
  GET `MANIFEST_URL`, парсинг JSON, выбор файла под ОС; `available` = версия новее (файл может отсутствовать).
- `download_asset(asset, dest_dir, progress) -> Result<PathBuf, CoreError>`: синхронное скачивание через ureq
  (таймаут 900 с), запись в `.part`, SHA-256 потоком, удаление `.part` при несовпадении, атомарное переименование;
  `progress(скачано, всего)` вызывается примерно раз в 256 КБ; всего = 0 если нет Content-Length.
- `safe_file_name(name)`: берёт только имя файла и заменяет недопустимые символы на `_` (защита от `../`).
- `sha256_hex`, `sh_quote`, `linux_apply_script(pid, new_file, target)`, `write_linux_apply_script(dir, pid, new_file, target)`:
  скрипт ждёт завершения процесса лаунчера (`kill -0 pid`), копирует новый AppImage в `target.update.$$`,
  делает `chmod +x`, заменяет `target` через `mv -f`, запускает его; если заменить не удалось, запускает новый файл напрямую.

## Тесты
`cargo test -p launcher-core update`: `compares_versions_numerically`, `check_update_picks_asset_for_platform`,
`update_handles_missing_platform_asset`, `sanitizes_update_file_name`, `linux_apply_script_waits_and_replaces_appimage`.
Всего в ядре 78 тестов.

## Связь с оболочкой
Tauri-команды `app_version`, `check_update`, `install_update`, `update_progress` в `src-tauri/src/main.rs`:
- `install_update` проверяет наличие обновления и файла, качает в `data_dir/updates`, на Linux требует переменную
  `APPIMAGE` (иначе ошибка «только для AppImage»), пишет и запускает `/bin/sh apply-update.sh`, на Windows запускает
  скачанный installer с `/S`; через 1.5 с вызывает `app.exit(0)`.
- Прогресс хранится в `UPDATE_PROGRESS: Mutex<Option<UpdateProgress>>` и читается командой `update_progress`.
- Секрет `RELEASES_TOKEN` в GitHub Actions нужен только для публикации в публичный репозиторий релизов; в сам лаунчер
  токен не вшивается.
