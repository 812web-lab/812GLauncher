# overlay.rs — внутриигровой оверлей: метрики и FPS

Плагин оверлея: прозрачное полноэкранное окно поверх игры (см. `tauri-main.md` и `ui.md`), метрики собирает ядро.
Окно видно поверх полноэкранных игр (KWin-правило `layer=7`), клики проходят сквозь него
(`set_ignore_cursor_events(true)`), скрывается сразу после выхода из игры и при закрытии лаунчера. Горячая клавиша
Shift+Num 8 переключает показ. Настройки: вкладка ОВЕРЛЕЙ в лаунчере.

## Метрики (`OverlayMetrics`)
`fps: Option<f64>`, `cpu_percent: Option<f32>`, `ram_used_mb/ram_total_mb: Option<u64>`,
`gpu_percent: Option<f32>`, `vram_used_mb/vram_total_mb: Option<u64>`.

- **CPU**: `/proc/stat` (строка `cpu`), средняя загрузка всех ядер = дельта `(total - idle) / total` от предыдущего
  вызова (`LAST_CPU: Mutex<Option<(total, idle)>>`). Первый вызов вернёт `None` (нужен второй для дельты).
- **RAM**: `/proc/meminfo` — `MemTotal`, `MemAvailable`; занято = total - available.
- **CPU temp**: `cpu_temp_c()` — средняя температура процессора из `/sys/class/hwmon`: hwmon с `name` = `coretemp` /
  `k10temp` / `zenpower` / `cpu_thermal`. Для `coretemp` берётся среднее по всем датчикам `Core N` (Package id 0
  исключается: это пиковая точка, из-за неё HUD показывал 61 при 51 у системного монитора); если ядерных меток нет
  (k10temp), среднее по `Tctl`/`Tdie`, иначе среднее по всем датчикам hwmon (`cpu_temp_from_hwmon_root`). Запасной путь —
  `/sys/class/thermal/thermal_zone*` с типом `x86_pkg_temp` / `TCPU` / `cpu-thermal` (`cpu_temp_from_thermal_root`).
  Значения sysfs в миллиградусах нормализуются (`52000` → `52.0`). Живая проверка: `glctl overlay` → `cpu_temp_c: 54.0`
  при среднем по ядрам, Package id 0 в тот же момент около 62.
- **GPU/VRAM/temp**: `nvidia-smi --query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu --format=csv,noheader,nounits`
  (кэш 900 мс), парсер `parse_nvidia_ext` (4-й столбец `temperature.gpu`; `N/A`/пусто → `None`), старый `parse_nvidia`
  оставлен для 3 полей. Запасной путь — sysfs AMD (`gpu_busy_percent`, `mem_info_vram_used/total` и `hwmon/hwmon*/temp1_input`).
  Нет GPU/инструмента → `None` (в UI «—»). Живая проверка: `gpu_temp_c: 49.23`.
- **FPS**: лог MangoHud. `mangohud_dir() = data_dir()/mangohud`, `mangohud_env_vars()` выставляет игре
  `MANGOHUD=1` и `MANGOHUD_CONFIG=output_folder=<dir>,log_interval=100,autostart_log=1,alpha=0.0,background_alpha=0.0`.
  `alpha=0` скрывает собственный HUD MangoHud, чтобы не было чужого счётчика; лог FPS при этом пишется. `no_display`
  использовать нельзя: в MangoHud 0.8.4 он отключает и запись лога (исправлено только в коммите от 28.10.2026). Проверено
  на WoW из Battle.net: FPS отображается, HUD MangoHud не виден. (Оболочка добавляет переменные при запуске игр.) `mangohud_fps()` берёт самый свежий `.csv` в папке (изменён ≤ 4 с назад) и читает
  последнюю строку, первый столбец = FPS (`parse_mangohud_fps`). MangoHud не установлен/игра не запущена через
  лаунчер с MangoHud → `None`.

## Конфиг `[overlay]`
`OverlayConfig { enabled, visible, fps, cpu, cpu_temp, ram, gpu, gpu_temp, vram, position, orientation, order }`:
позиция `top-left|top-right|bottom-left|bottom-right`, ориентация `horizontal|vertical`, порядок
`order = ["fps","cpu","ram","gpu","vram"]`. `normalized()` чинит неизвестные значения и дубли.

## Тесты
`parses_nvidia_line`, `parses_nvidia_temperature`, `cpu_temp_averages_cores_and_falls_back_to_sensors`, `parses_presentmon_header_and_row`, `parses_mangohud_last_fps`, `mangohud_config_hides_hud_and_keeps_logging`, `overlay_config_normalizes`.

## Windows 11
- **CPU %**: `GetSystemTimes` (kernel32), дельта idle/total, аналог `/proc/stat`.
- **ОЗУ**: `GlobalMemoryStatusEx` (total/avail физической памяти), занято = total - avail.
- **GPU/VRAM/темп**: сначала `nvidia-smi --query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu`
  (запуск с `CREATE_NO_WINDOW`), иначе PowerShell: сенсоры LibreHardwareMonitor/OpenHardwareMonitor через WMI
  (`Temperature`, `Load`, `SmallData` GPU Memory Used/Total), для CPU-температуры запасной путь
  `MSAcpi_ThermalZoneTemperature` (Кельвины * 10 → °C). Результат кэшируется на 5 с (`WIN_SENSORS`).
- **FPS**: встроенный `PresentMon.exe` (v2.6.1, ресурс `resources/bin/PresentMon.exe`, раскладывается в `data_dir/bin`)
  запускается оболочкой при старте игры (`run_action`, kind launch/launch_direct) с аргументами
  `--output_stdout --no_console_stats --session_name 812GLauncher --stop_existing_session`. Поток читает CSV из stdout,
  находит колонки `Application` и `MsBetweenPresents` (`parse_presentmon_header`), считает `FPS = 1000 / ms`
  (`parse_presentmon_row`) и складывает в `WIN_FPS` (`windows_present_report`). `collect()` берёт FPS для exe активного
  окна (`GetForegroundWindow` → PID → `QueryFullProcessImageNameW`, `windows_fps`, свежесть < 2 с). На выходе из
  лаунчера PresentMon гасится (`RunEvent::ExitRequested/Exit`).
- **Ограничения**: на Windows без LibreHardwareMonitor и без ACPI thermal zone температура CPU/AMD GPU = `None` («—»).
  PresentMon требует ETW; если система не даёт сессию без прав администратора, FPS останется «—». Глобальная Shift+Num 8
  на Windows — `RegisterHotKey` в `src-tauri/src/main.rs` (`win_hotkey`), на Linux — KGlobalAccel.
