# glctl — консольная утилита ядра

`crates/core/src/bin/glctl.rs`. Сборка: `cargo build -p launcher-core --bin glctl` → `target/debug/glctl`.
Работает без GUI, читает тот же `config.toml` (переопределение `--config <путь>`), печатает JSON в stdout
(ошибки — в stderr, код возврата 1/2). Удобна для отладки и живых проверок.

| Команда | Что делает |
|---|---|
| `glctl status` | `Vec<ProviderStatus>` всех включённых плагинов |
| `glctl library` | `LibraryReport`: игры всех магазинов + статусы + ошибки |
| `glctl protons` | `proton::discover(cfg)` — найденные сборки Proton |
| `glctl sysinfo` | `sysinfo::collect()`: ОС, ядро, окружение, CPU, ОЗУ, GPU и VRAM (для окна «О моей системе») |
| `glctl overlay` | `overlay::collect()` (два замера с паузой 300 мс): FPS, ЦП %, ОЗУ, ГП %, VRAM, температуры ЦП и ГП |
| `glctl components <app_name>` | `refresh_options` (свежий SDL из API + языки): `{components, languages}` |
| `glctl install-args <id> [компонент...] [lang=ru,de\|lang=all]` | Аргументы `legendary install` как их соберёт лаунчер |
| `glctl reqs <steam\|epic> <id> [название]` | Системные требования (`steam_requirements` / `epic_requirements`) |
| `glctl steam-store <cookies-файл> [steam_id]` | Разбор Netscape-cookie и `fetch_owned_games` (купленные игры Steam), сохраняет кэш |
| `glctl preflight <store> <install\|launch>` | Проверки окружения (`bootstrap::preflight`) |
| `glctl install <store> <id>` / `glctl launch <store> <id>` | Печатает `Action` от ядра (не запускает процесс: исполняет оболочка) |
| `glctl launch-direct <store> <id>` | То же для прямого запуска: для Battle.net `launch_direct` (exe игры через `proton run` без Battle.net и Steam), для остальных = launch |
| `glctl bnet-status` | `{installed, exe, bnet_exe, bnet_dir, prefix, proton_used, db_path}`: лаунчер Battle.net, его exe, наш префикс, какой Proton выбран для Battle.net, найденный `product.db` |

Примеры живых проверок:

```bash
./target/debug/glctl reqs steam 620
./target/debug/glctl reqs epic Limbo Limbo
./target/debug/glctl install-args Fortnite high_assets lang=ru
./target/debug/glctl bnet-status
./target/debug/glctl launch battlenet WoWF
./target/debug/glctl launch-direct battlenet WoWF
./target/debug/glctl library | python3 -c "import json,sys; d=json.load(sys.stdin); print(len(d['games']), d['statuses'])"
```

Запуск legendary с аргументами из glctl (для проверки без GUI):

```bash
python3 - <<'EOF'
import json, subprocess, os
args = json.loads(subprocess.run(["./target/debug/glctl","install-args","Fortnite","lang=ru"],capture_output=True,text=True).stdout)
p = os.path.expanduser("~/.config/812glauncher/bin/legendary")
subprocess.run([p] + args, stdin=subprocess.DEVNULL)
EOF
```
(долгую загрузку прерывать Ctrl+C; после проверок убивать legendary-процессы и закрывать лаунчер).
