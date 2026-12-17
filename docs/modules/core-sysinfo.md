# sysinfo.rs — информация о системе для окна «О моей системе»

Локальный сбор данных о компьютере (без сети): используется Tauri-командой `system_info` и `glctl sysinfo`.

## Структура `SystemInfo`
`os_name`, `kernel`, `desktop`, `hostname`, `cpu_model`, `cpu_threads`, `ram_used_mb`, `ram_total_mb`, `gpu_name`,
`gpu_vram_mb` (все поля сериализуются в JSON для UI).

## Источники
- **ОС**: `/etc/os-release` (`PRETTY_NAME`), парсер `parse_os_release`.
- **Ядро**: `/proc/sys/kernel/osrelease`.
- **Графическая среда**: `XDG_CURRENT_DESKTOP`, `XDG_SESSION_TYPE`, `KDE_SESSION_VERSION` (например, `KDE Plasma 6 (Wayland)`).
- **Компьютер**: `/etc/hostname` (запасной вариант — переменная `HOSTNAME`).
- **CPU**: `/proc/cpuinfo` (`model name`, число строк `processor`); `parse_cpu_model`, `parse_cpu_threads`.
- **ОЗУ**: `/proc/meminfo` (`MemTotal`, `MemAvailable`) -> занято/всего в МБ; `parse_meminfo` (тест: 16303328 КБ = 15921 МБ).
- **GPU/VRAM**: `nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits` (`parse_nvidia_gpu`, деление по
  последней запятой, название GPU может содержать запятые/скобки); запасной путь — AMD sysfs
  (`/sys/class/drm/card*/device/{vendor=0x1002,mem_info_vram_total,product_name}`). Нет данных: `gpu_name = "Не определена"`,
  `gpu_vram_mb = 0` (UI показывает «Нет данных»).

## Тесты
`parses_os_release`, `parses_cpuinfo`, `parses_meminfo`, `parses_nvidia_gpu_line`.
