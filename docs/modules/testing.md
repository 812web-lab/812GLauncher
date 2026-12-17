# Как проверять проект

## 1. Тесты ядра (быстро, без сети)

```bash
cd /home/mym812/812WEB/812GLauncher
cargo test -p launcher-core          # 78 тестов: config, vdf, protobuf, auth, steam_store, providers, proton, sysinfo,
                                     # battlenet_launcher, installs (парсер + spawn), components, requirements,
                                     # playtime, profiles, registry
```

Тесты, меняющие `812GLAUNCHER_HOME`, работают в temp-папках и берут общий замок `crate::TEST_ENV_LOCK`
(иначе параллельные тесты перебивают друг другу окружение). Сеть в тестах подменяется моками `HttpClient`.

## 2. Синтаксис UI и сборка

```bash
node --check ui/app.js
cargo build -q -p launcher-core --bin glctl
(cd src-tauri && cargo build)
```

## 3. Демо-UI в браузере (вёрстка, клики, модалка)

Через Browser Use: `goto_url("file:///home/mym812/812WEB/812GLauncher/ui/index.html?r=N")` (`r` — произвольный,
для сброса кэша), ждать ~0.9 с. Демо-данные: Fortnite (Epic, 3 компонента + 8 языков), Portal и др. (Steam).
Проверить: список/фильтры, карточку (требования, блок установки), окно «УСТАНОВКА: FORTNITE» (компоненты + языки),
кнопку «УСТАНОВИТЬ (+N)», статус после подтверждения (в note мока видны выбранные компоненты/языки), скриншот.

## 4. Живые проверки без GUI (glctl)

- `glctl library`, `glctl status` — библиотека/статусы на реальных данных;
- `glctl protons` — найденные Proton;
- `glctl reqs steam 620`, `glctl reqs epic Limbo Limbo` — требования из магазинов;
- `glctl components Fortnite`, `glctl install-args Fortnite high_assets lang=ru` — SDL и аргументы legendary;
- запуск legendary с этими аргументами (stdin=/dev/null) на 15-30 с с SIGINT: убедиться, что есть «Install size» и строки
  «= Progress:», нет `EOFError`; проверить `~/.config/legendary/config.ini` (`install_tags`);
- Battle.net: `glctl launch battlenet WoWF` печатает действие (`proton run ... Battle.net.exe --disable-gpu --exec=launch WoWF`,
  если Battle.net установлен, иначе `battlenet://WoWF`); `glctl launch-direct battlenet WoWF` (прямой запуск exe игры без Battle.net и Steam), `glctl bnet-status`. Проба отрисовки окна входа: запустить `Battle.net.exe --disable-gpu` через `proton run`
  с `STEAM_COMPAT_DATA_PATH=<база>/Battle.net`, подождать ~25 с, снять окно (`spectacle -b -f -n`) и посмотреть яркость/скриншот;
  проверить в `AppData/Local/Battle.net/Logs/battle.net-*.log` аргументы (`--disable-gpu`) и ошибки `UAuth`.

## 5. Живое окно Tauri

`./run.sh` (detached: `setsid nohup ./run.sh > /tmp/gl-run.log 2>&1 < /dev/null &`), ждать ~20-30 с (сборка+запуск),
проверка процесса `pgrep -af target/debug/812glauncher`, скриншот `spectacle -b -f -n -o ...` (окно справа).

## Правила гигиены проверок

- **После проверок закрывать всё, что запускала**: `pkill -x cargo-tauri; pkill -x 812glauncher`; legendary-процессы
  искать через `ps -eo pid,args | grep bin/legendary` (не `pkill -f "legendary install"` — убьёт собственный шелл).
  Процессы Wine/Battle.net в нашем префиксе закрывать `WINEPREFIX=~/Games/Battle.net/pfx <proton>/files/bin/wineserver -k`
  (то же делает кнопка «ЗАКРЫТЬ BATTLE.NET»).
- Реальные данные пользователя: не портить `~/.config/812glauncher/config.toml` (секреты), при необходимости
  использовать `812GLAUNCHER_HOME=/tmp/...` в тестах.
- Эмодзи/кириллица в именах файлов → ложные ошибки инструментов; проверка сборкой.
- После правок обновлять `docs/STATUS.md` (журнал) и при необходимости этот каталог `docs/modules/`.
