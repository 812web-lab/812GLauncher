//! Плагин внутриигрового оверлея: сбор метрик (FPS, CPU, RAM, GPU, VRAM, температуры ЦП и ГП).
//! FPS берётся из лога MangoHud (`<data_dir>/mangohud/MangoHud-*.csv`), если игра
//! запущена с `MANGOHUD=1` (переменные выставляются при запуске из лаунчера).
//! CPU/RAM — из /proc (Linux); GPU/VRAM — nvidia-smi, иначе sysfs AMD.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OverlayMetrics {
    /// Кадров в секунду (MangoHud), None = нет данных.
    pub fps: Option<f64>,
    /// Средняя загрузка CPU по всем ядрам, %.
    pub cpu_percent: Option<f32>,
    pub ram_used_mb: Option<u64>,
    pub ram_total_mb: Option<u64>,
    /// Общая температура процессора (Package/Tctl), °C.
    pub cpu_temp_c: Option<f32>,
    pub gpu_percent: Option<f32>,
    pub vram_used_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
    /// Температура видеокарты, °C.
    pub gpu_temp_c: Option<f32>,
}

/* --------------------------------------------------------------- CPU (/proc/stat) */

static LAST_CPU: Mutex<Option<(u64, u64)>> = Mutex::new(None);

/// Средняя загрузка всех ядер, % — дельта от предыдущего вызова (первый вызов вернёт None).
fn cpu_percent() -> Option<f32> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/stat").ok()?;
        let line = text.lines().next()?;
        let mut cols = line.split_whitespace();
        if cols.next()? != "cpu" {
            return None;
        }
        let nums: Vec<u64> = cols.filter_map(|c| c.parse::<u64>().ok()).collect();
        if nums.len() < 4 {
            return None;
        }
        let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
        let total: u64 = nums.iter().sum();
        let mut last = LAST_CPU.lock().unwrap_or_else(|e| e.into_inner());
        let result = match *last {
            Some((pt, pi)) if total > pt => {
                let dt = (total - pt) as f32;
                let di = idle.saturating_sub(pi) as f32;
                Some(((dt - di) / dt * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        };
        *last = Some((total, idle));
        result
    }
    #[cfg(target_os = "windows")]
    {
        win_cpu_percent()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

/* --------------------------------------------------------------- RAM (/proc/meminfo) */

fn ram_mb() -> Option<(u64, u64)> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let mut total_kb = 0u64;
        let mut avail_kb = 0u64;
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let key = parts.next().unwrap_or("");
            let val = parts.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            if key == "MemTotal:" {
                total_kb = val;
            } else if key == "MemAvailable:" {
                avail_kb = val;
            }
        }
        if total_kb == 0 {
            return None;
        }
        let used_kb = total_kb.saturating_sub(avail_kb);
        Some((used_kb / 1024, total_kb / 1024))
    }
    #[cfg(target_os = "windows")]
    {
        win_ram_mb()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

/* --------------------------------------------------------------- CPU temperature */

/// Миллиградусы (sysfs) или градусы -> °C с разумной проверкой диапазона.
fn normalize_temp(raw: f32) -> Option<f32> {
    let c = if raw > 200.0 { raw / 1000.0 } else { raw };
    (c > 0.0 && c < 150.0).then_some(c)
}

fn parse_temp_text(s: &str) -> Option<f32> {
    s.trim().parse::<f32>().ok().and_then(normalize_temp)
}

/// Общая температура CPU из hwmon: среднее по всем ядрам (coretemp Core N), а если
/// ядерных датчиков нет (k10temp/zenpower) — среднее по Tctl/Tdie, иначе среднее по всем датчикам.
/// Именно среднее, а не Package (пиковая точка) — так «общая температура» совпадает с системным монитором.
fn cpu_temp_from_hwmon_root(root: &std::path::Path) -> Option<f32> {
    let rd = std::fs::read_dir(root).ok()?;
    let mut all_values: Vec<f32> = Vec::new();
    for e in rd.flatten() {
        let dir = e.path();
        let name = std::fs::read_to_string(dir.join("name")).unwrap_or_default().trim().to_ascii_lowercase();
        let is_cpu = ["coretemp", "k10temp", "zenpower", "cpu_thermal", "cpu-thermal", "soc_thermal"]
            .iter()
            .any(|n| name == *n);
        if !is_cpu {
            continue;
        }
        let mut every: Vec<f32> = Vec::new();
        let mut cores: Vec<f32> = Vec::new();
        let mut preferred: Vec<f32> = Vec::new();
        let Ok(files) = std::fs::read_dir(&dir) else { continue };
        for f in files.flatten() {
            let fname = f.file_name().to_string_lossy().to_string();
            if !fname.starts_with("temp") || !fname.ends_with("_input") {
                continue;
            }
            let Some(t) = std::fs::read_to_string(f.path()).ok().as_deref().and_then(parse_temp_text) else { continue };
            let label_path = f.path().with_file_name(fname.replace("_input", "_label"));
            let label = std::fs::read_to_string(label_path).unwrap_or_default().to_ascii_lowercase();
            every.push(t);
            if label.contains("core") && !label.contains("package") {
                cores.push(t);
            } else if label.contains("package") || label.contains("tctl") || label.contains("tdie") || label.contains("cpu") {
                preferred.push(t);
            }
        }
        if !cores.is_empty() {
            all_values.extend(cores);
        } else if !preferred.is_empty() {
            all_values.extend(preferred);
        } else {
            all_values.extend(every);
        }
    }
    if all_values.is_empty() {
        return None;
    }
    let sum: f32 = all_values.iter().sum();
    Some(sum / all_values.len() as f32)
}

/// Запасной путь: /sys/class/thermal/thermal_zone* с типом x86_pkg_temp/TCPU/cpu-thermal.
fn cpu_temp_from_thermal_root(root: &std::path::Path) -> Option<f32> {
    let rd = std::fs::read_dir(root).ok()?;
    let mut best: Option<f32> = None;
    for e in rd.flatten() {
        let dir = e.path();
        let ty = std::fs::read_to_string(dir.join("type")).unwrap_or_default().trim().to_ascii_lowercase();
        let is_cpu = ["x86_pkg_temp", "tcpu", "cpu-thermal", "cpu_thermal", "soc_thermal"]
            .iter()
            .any(|n| ty.contains(n));
        if !is_cpu {
            continue;
        }
        if let Some(t) = std::fs::read_to_string(dir.join("temp")).ok().as_deref().and_then(parse_temp_text) {
            best = Some(best.map(|b: f32| b.max(t)).unwrap_or(t));
        }
    }
    best
}

fn cpu_temp_c() -> Option<f32> {
    #[cfg(target_os = "linux")]
    {
        cpu_temp_from_hwmon_root(std::path::Path::new("/sys/class/hwmon"))
            .or_else(|| cpu_temp_from_thermal_root(std::path::Path::new("/sys/class/thermal")))
    }
    #[cfg(target_os = "windows")]
    {
        win_sensors().cpu_temp_c
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

/* --------------------------------------------------------------- GPU / VRAM */

#[derive(Debug, Clone, Copy, Default)]
struct GpuReading {
    util: Option<f32>,
    used_mb: Option<u64>,
    total_mb: Option<u64>,
    temp_c: Option<f32>,
}

impl GpuReading {
    fn any(&self) -> bool {
        self.util.is_some() || self.used_mb.is_some() || self.total_mb.is_some() || self.temp_c.is_some()
    }
}

struct GpuSample {
    at: Instant,
    value: Option<GpuReading>,
}

static GPU_CACHE: Mutex<Option<GpuSample>> = Mutex::new(None);
const GPU_TTL: Duration = Duration::from_millis(900);

fn gpu_value() -> Option<GpuReading> {
    {
        let cache = GPU_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = cache.as_ref() {
            if s.at.elapsed() < GPU_TTL {
                return s.value;
            }
        }
    }
    #[cfg(target_os = "windows")]
    let value = query_nvidia().or_else(win_gpu_fallback);
    #[cfg(not(target_os = "windows"))]
    let value = query_nvidia().or_else(query_amd_sysfs);
    let mut cache = GPU_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    *cache = Some(GpuSample { at: Instant::now(), value });
    value
}

/// nvidia-smi: utilization.gpu, memory.used, memory.total (МБ), temperature.gpu (°C).
fn query_nvidia() -> Option<GpuReading> {
    let mut cmd = std::process::Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu",
        "--format=csv,noheader,nounits",
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_nvidia_ext(&String::from_utf8_lossy(&out.stdout))
}

/// Разбор строки nvidia-smi с температурой (4-й столбец может быть пустым/N/A).
pub fn parse_nvidia_ext(text: &str) -> Option<GpuReading> {
    let line = text.lines().find(|l| !l.trim().is_empty())?;
    let cols: Vec<&str> = line.split(',').map(|c| c.trim()).collect();
    if cols.len() < 3 {
        return None;
    }
    let util = cols[0].parse::<f32>().ok()?;
    let used = cols[1].parse::<u64>().ok()?;
    let total = cols[2].parse::<u64>().ok()?;
    let temp = cols.get(3).and_then(|c| c.parse::<f32>().ok()).and_then(normalize_temp);
    Some(GpuReading { util: Some(util), used_mb: Some(used), total_mb: Some(total), temp_c: temp })
}

/// Совместимый разбор без температуры (используется в документации/старых проверках).
pub fn parse_nvidia(text: &str) -> Option<(f32, u64, u64)> {
    parse_nvidia_ext(text).and_then(|g| Some((g.util?, g.used_mb?, g.total_mb?)))
}

/// AMD (amdgpu): gpu_busy_percent, mem_info_vram_used/total и temp1_input в sysfs.
fn query_amd_sysfs() -> Option<GpuReading> {
    let drm = std::fs::read_dir("/sys/class/drm").ok()?;
    for e in drm.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let dev = e.path().join("device");
        let busy = std::fs::read_to_string(dev.join("gpu_busy_percent"))
            .ok()
            .and_then(|t| t.trim().parse::<f32>().ok());
        let used = std::fs::read_to_string(dev.join("mem_info_vram_used"))
            .ok()
            .and_then(|t| t.trim().parse::<u64>().ok());
        let total = std::fs::read_to_string(dev.join("mem_info_vram_total"))
            .ok()
            .and_then(|t| t.trim().parse::<u64>().ok());
        if let (Some(busy), Some(used), Some(total)) = (busy, used, total) {
            let mut temp = None;
            if let Ok(hw) = std::fs::read_dir(dev.join("hwmon")) {
                for he in hw.flatten() {
                    if let Some(t) = std::fs::read_to_string(he.path().join("temp1_input"))
                        .ok()
                        .as_deref()
                        .and_then(parse_temp_text)
                    {
                        temp = Some(temp.map(|m: f32| m.max(t)).unwrap_or(t));
                    }
                }
            }
            return Some(GpuReading {
                util: Some(busy),
                used_mb: Some(used / (1024 * 1024)),
                total_mb: Some(total / (1024 * 1024)),
                temp_c: temp,
            });
        }
    }
    None
}

/* --------------------------------------------------------------- FPS (MangoHud) */

/// Папка логов MangoHud, которую мы задаём играм при запуске.
pub fn mangohud_dir() -> PathBuf {
    crate::paths::data_dir().join("mangohud")
}

/// Переменные окружения для запуска игры с MangoHud (логирование FPS для оверлея).
///
/// Важно: в MangoHud 0.8.4 (и раньше) опция `no_display` отключает и запись лога:
/// `autostart_log` не запускается, CSV не создаётся (исправлено в MangoHud только 28.10.2026).
/// Поэтому HUD скрываем прозрачностью `alpha=0.0,background_alpha=0.0`, а не `no_display`:
/// лог пишется, а собственный счётчик MangoHud в игре не видно.
pub fn mangohud_env_vars() -> Vec<(String, String)> {
    let dir = mangohud_dir();
    vec![
        ("MANGOHUD".to_string(), "1".to_string()),
        (
            "MANGOHUD_CONFIG".to_string(),
            format!(
                "output_folder={},log_interval=100,autostart_log=1,alpha=0.0,background_alpha=0.0",
                dir.to_string_lossy()
            ),
        ),
    ]
}

/// Последнее значение FPS из свежего лога MangoHud (файл менялся меньше 4 секунд назад).
pub fn mangohud_fps() -> Option<f64> {
    let dir = mangohud_dir();
    let entries = std::fs::read_dir(&dir).ok()?;
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for e in entries.flatten() {
        let p = e.path();
        let is_csv = p
            .file_name()
            .map(|n| {
                let n = n.to_string_lossy().to_ascii_lowercase();
                n.ends_with(".csv") || n.contains("mangohud")
            })
            .unwrap_or(false);
        if !is_csv {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let Ok(modified) = meta.modified() else { continue };
        if modified.elapsed().map(|d| d.as_secs() > 4).unwrap_or(true) {
            continue;
        }
        if newest.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
            newest = Some((modified, p));
        }
    }
    let (_, path) = newest?;
    let text = std::fs::read_to_string(&path).ok()?;
    parse_mangohud_fps(&text)
}

/// Последняя строка лога MangoHud: первый столбец — fps.
pub fn parse_mangohud_fps(log: &str) -> Option<f64> {
    for line in log.lines().rev() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let first = line.split(',').next()?.trim();
        if let Ok(v) = first.parse::<f64>() {
            return Some(v);
        }
    }
    None
}

/* --------------------------------------------------------------- Windows (Win32 API + датчики) */

#[cfg(target_os = "windows")]
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Clone, Copy, Default)]
struct WinFileTime {
    dwLowDateTime: u32,
    dwHighDateTime: u32,
}

#[cfg(target_os = "windows")]
fn win_ft(v: WinFileTime) -> u64 {
    ((v.dwHighDateTime as u64) << 32) | v.dwLowDateTime as u64
}

#[cfg(target_os = "windows")]
#[repr(C)]
#[allow(non_snake_case)]
struct WinMemoryStatusEx {
    dwLength: u32,
    dwMemoryLoad: u32,
    ullTotalPhys: u64,
    ullAvailPhys: u64,
    ullTotalPageFile: u64,
    ullAvailPageFile: u64,
    ullTotalVirtual: u64,
    ullAvailVirtual: u64,
    ullAvailExtendedVirtual: u64,
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(
        lpIdleTime: *mut WinFileTime,
        lpKernelTime: *mut WinFileTime,
        lpUserTime: *mut WinFileTime,
    ) -> i32;
    fn GlobalMemoryStatusEx(lpBuffer: *mut WinMemoryStatusEx) -> i32;
}

#[cfg(target_os = "windows")]
static WIN_CPU_LAST: Mutex<Option<(u64, u64)>> = Mutex::new(None);

/// Загрузка CPU на Windows через GetSystemTimes (kernel time включает idle, как в /proc/stat).
#[cfg(target_os = "windows")]
fn win_cpu_percent() -> Option<f32> {
    let mut idle = WinFileTime::default();
    let mut kernel = WinFileTime::default();
    let mut user = WinFileTime::default();
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    let idle_v = win_ft(idle);
    let total_v = win_ft(kernel) + win_ft(user);
    let mut last = WIN_CPU_LAST.lock().unwrap_or_else(|e| e.into_inner());
    let result = match *last {
        Some((pt, pi)) if total_v > pt => {
            let dt = (total_v - pt) as f32;
            let di = idle_v.saturating_sub(pi) as f32;
            Some(((dt - di) / dt * 100.0).clamp(0.0, 100.0))
        }
        _ => None,
    };
    *last = Some((total_v, idle_v));
    result
}

/// ОЗУ на Windows через GlobalMemoryStatusEx -> (занято МБ, всего МБ).
#[cfg(target_os = "windows")]
fn win_ram_mb() -> Option<(u64, u64)> {
    let mut m = WinMemoryStatusEx {
        dwLength: std::mem::size_of::<WinMemoryStatusEx>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut m) };
    if ok == 0 || m.ullTotalPhys == 0 {
        return None;
    }
    let total_mb = m.ullTotalPhys / (1024 * 1024);
    let avail_mb = m.ullAvailPhys / (1024 * 1024);
    Some((total_mb.saturating_sub(avail_mb), total_mb))
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy, Default)]
struct WinSensors {
    cpu_temp_c: Option<f32>,
    gpu_temp_c: Option<f32>,
    gpu_util: Option<f32>,
    gpu_used_mb: Option<u64>,
    gpu_total_mb: Option<u64>,
}

#[cfg(target_os = "windows")]
static WIN_SENSORS: Mutex<Option<(Instant, WinSensors)>> = Mutex::new(None);

/// Датчики температуры/GPU на Windows. Универсального API нет: пробуем
/// LibreHardwareMonitor/OpenHardwareMonitor (WMI) и ACPI thermal zone через PowerShell.
/// Результат кэшируется на 5 секунд, чтобы не запускать PowerShell на каждый опрос оверлея.
#[cfg(target_os = "windows")]
fn win_sensors() -> WinSensors {
    {
        let cache = WIN_SENSORS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, val)) = cache.as_ref() {
            if at.elapsed() < Duration::from_secs(5) {
                return *val;
            }
        }
    }
    let val = query_windows_sensors().unwrap_or_default();
    let mut cache = WIN_SENSORS.lock().unwrap_or_else(|e| e.into_inner());
    *cache = Some((Instant::now(), val));
    val
}

#[cfg(target_os = "windows")]
fn query_windows_sensors() -> Option<WinSensors> {
    let script = r#"$ErrorActionPreference='SilentlyContinue'; $o=@{}; foreach($ns in @('root/LibreHardwareMonitor','root/OpenHardwareMonitor')){ try { $s=Get-CimInstance -Namespace $ns -ClassName Sensor -ErrorAction Stop; if($s){ $c=$s | Where-Object { $_.SensorType -eq 'Temperature' -and ($_.Name -match 'CPU (Package|Core|Die|Tctl)|Core Average|Package|Tctl|Tdie') } | Sort-Object Value -Descending | Select-Object -First 1; if($c -and -not $o.cpu_temp){ $o.cpu_temp=[double]$c.Value }; $g=$s | Where-Object { $_.SensorType -eq 'Temperature' -and ($_.Name -match 'GPU (Core|Hot|Package)|GPU') } | Sort-Object Value -Descending | Select-Object -First 1; if($g -and -not $o.gpu_temp){ $o.gpu_temp=[double]$g.Value }; $gl=$s | Where-Object { $_.SensorType -eq 'Load' -and ($_.Name -match 'GPU (Core|Total)|GPU') } | Sort-Object Value -Descending | Select-Object -First 1; if($gl -and -not $o.gpu_load){ $o.gpu_load=[double]$gl.Value }; $vm=$s | Where-Object { $_.SensorType -eq 'SmallData' -and ($_.Name -match 'GPU Memory Used') } | Select-Object -First 1; if($vm -and -not $o.vram_used){ $o.vram_used=[double]$vm.Value }; $vt=$s | Where-Object { $_.SensorType -eq 'SmallData' -and ($_.Name -match 'GPU Memory Total') } | Select-Object -First 1; if($vt -and -not $o.vram_total){ $o.vram_total=[double]$vt.Value } } } catch {} }; if(-not $o.cpu_temp){ try { $t=Get-CimInstance -Namespace root/WMI -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction Stop | Sort-Object CurrentTemperature -Descending | Select-Object -First 1; if($t){ $o.cpu_temp=[math]::Round(($t.CurrentTemperature/10)-273.15,1) } } catch {} }; if($o.Count -gt 0){ $o | ConvertTo-Json -Compress } else { '{}' }"#;
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(0x08000000)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let num = |key: &str| v.get(key).and_then(|x| x.as_f64());
    let s = WinSensors {
        cpu_temp_c: num("cpu_temp").map(|x| x as f32).filter(|x| *x > 0.0 && *x < 150.0),
        gpu_temp_c: num("gpu_temp").map(|x| x as f32).filter(|x| *x > 0.0 && *x < 150.0),
        gpu_util: num("gpu_load").map(|x| x as f32).map(|x| x.clamp(0.0, 100.0)),
        gpu_used_mb: num("vram_used").map(|x| x as u64),
        gpu_total_mb: num("vram_total").map(|x| x as u64),
    };
    Some(s)
}

#[cfg(target_os = "windows")]
fn win_gpu_fallback() -> Option<GpuReading> {
    let s = win_sensors();
    let r = GpuReading {
        util: s.gpu_util,
        used_mb: s.gpu_used_mb,
        total_mb: s.gpu_total_mb,
        temp_c: s.gpu_temp_c,
    };
    r.any().then_some(r)
}

/* --------------------------------------------------------------- FPS на Windows (PresentMon) */

/// Разбор строки CSV PresentMon (поддерживает кавычки и удвоенные кавычки).
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ',' {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    out.push(cur);
    out
}

/// Находит индексы колонок Application и MsBetweenPresents в заголовке CSV PresentMon.
pub fn parse_presentmon_header(line: &str) -> Option<(usize, usize)> {
    let line = line.trim_start_matches('\u{feff}');
    let cols = parse_csv_line(line);
    let app = cols.iter().position(|c| c.trim().eq_ignore_ascii_case("Application"))?;
    let ms = cols.iter().position(|c| c.trim().eq_ignore_ascii_case("MsBetweenPresents"))?;
    Some((app, ms))
}

/// Строка PresentMon -> (имя процесса, FPS = 1000 / MsBetweenPresents).
pub fn parse_presentmon_row(line: &str, app_idx: usize, ms_idx: usize) -> Option<(String, f64)> {
    let line = line.trim_start_matches('\u{feff}');
    let cols = parse_csv_line(line);
    let app = cols.get(app_idx)?.trim().trim_matches('"').trim();
    if app.is_empty() {
        return None;
    }
    let ms: f64 = cols.get(ms_idx)?.trim().parse().ok()?;
    if !(ms > 0.001 && ms.is_finite()) {
        return None;
    }
    let fps = 1000.0 / ms;
    if !(0.5..=5000.0).contains(&fps) {
        return None;
    }
    Some((app.to_string(), fps))
}

#[cfg(target_os = "windows")]
static WIN_FPS: Mutex<Option<std::collections::HashMap<String, (Instant, f64)>>> = Mutex::new(None);

/// Принять FPS от потока чтения PresentMon (вызывается из оболочки).
#[cfg(target_os = "windows")]
pub fn windows_present_report(app: &str, fps: f64) {
    let key = app.trim().to_ascii_lowercase();
    if key.is_empty() || !(fps.is_finite() && fps > 0.0) {
        return;
    }
    let mut guard = WIN_FPS.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(std::collections::HashMap::new);
    map.insert(key, (Instant::now(), fps));
    // Чистим давно не обновлявшиеся процессы, чтобы карта не росла.
    if map.len() > 64 {
        map.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(3));
    }
}

/// Сбросить накопленные значения при старте нового захвата PresentMon.
#[cfg(target_os = "windows")]
pub fn windows_present_reset() {
    let mut guard = WIN_FPS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(map) = guard.as_mut() {
        map.clear();
    }
}

#[cfg(target_os = "windows")]
#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut std::ffi::c_void;
    fn GetWindowThreadProcessId(hWnd: *mut std::ffi::c_void, lpdwProcessId: *mut u32) -> u32;
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> *mut std::ffi::c_void;
    fn QueryFullProcessImageNameW(
        hProcess: *mut std::ffi::c_void,
        dwFlags: u32,
        lpExeName: *mut u16,
        lpdwSize: *mut u32,
    ) -> i32;
    fn CloseHandle(hObject: *mut std::ffi::c_void) -> i32;
}

/// Имя exe процесса активного окна в нижнем регистре (Windows).
#[cfg(target_os = "windows")]
fn foreground_exe_name() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let name = full.rsplit(['\\', '/']).next().unwrap_or(&full).trim().to_ascii_lowercase();
        (!name.is_empty()).then_some(name)
    }
}

/// FPS из PresentMon для активного (foreground) приложения; данные свежее 2 секунд.
#[cfg(target_os = "windows")]
fn windows_fps() -> Option<f64> {
    let exe = foreground_exe_name()?;
    let guard = WIN_FPS.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.as_ref()?;
    let (at, fps) = map.get(&exe)?;
    (at.elapsed() < Duration::from_secs(2)).then_some(*fps)
}

/* --------------------------------------------------------------- сбор */

/// Снять все метрики. Вызовы лучше делать не чаще 2 раз в секунду.
pub fn collect() -> OverlayMetrics {
    let cpu = cpu_percent();
    let (ram_used_mb, ram_total_mb) = match ram_mb() {
        Some((u, t)) => (Some(u), Some(t)),
        None => (None, None),
    };
    let gpu = gpu_value();
    #[cfg(target_os = "windows")]
    let fps = windows_fps().or_else(mangohud_fps);
    #[cfg(not(target_os = "windows"))]
    let fps = mangohud_fps();
    OverlayMetrics {
        fps,
        cpu_percent: cpu,
        ram_used_mb,
        ram_total_mb,
        cpu_temp_c: cpu_temp_c(),
        gpu_percent: gpu.and_then(|g| g.util),
        vram_used_mb: gpu.and_then(|g| g.used_mb),
        vram_total_mb: gpu.and_then(|g| g.total_mb),
        gpu_temp_c: gpu.and_then(|g| g.temp_c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvidia_line() {
        let v = parse_nvidia("12, 345, 8192\n").unwrap();
        assert_eq!(v.0, 12.0);
        assert_eq!(v.1, 345);
        assert_eq!(v.2, 8192);
        assert!(parse_nvidia("n/a, 1, 2").is_none());
    }

    #[test]
    fn mangohud_config_hides_hud_and_keeps_logging() {
        let vars = mangohud_env_vars();
        let cfg = vars
            .iter()
            .find(|(k, _)| k == "MANGOHUD_CONFIG")
            .map(|(_, v)| v.clone())
            .unwrap();
        assert!(cfg.contains("autostart_log=1"), "{cfg}");
        assert!(cfg.contains("alpha=0.0,background_alpha=0.0"), "{cfg}");
        assert!(!cfg.contains("no_display"), "{cfg}");
    }

    #[test]
    fn parses_presentmon_header_and_row() {
        let header = "Application,ProcessID,SwapChainAddress,MsBetweenPresents,MsInPresentAPI";
        let (app, ms) = parse_presentmon_header(header).unwrap();
        assert_eq!((app, ms), (0, 3));
        let (name, fps) = parse_presentmon_row("game.exe,1234,0x1,16.6667,0.5", app, ms).unwrap();
        assert_eq!(name, "game.exe");
        assert!((fps - 60.0).abs() < 0.01);
        let (q, fps2) = parse_presentmon_row("\"My, Game.exe\",42,0x1,8.333,0.2", app, ms).unwrap();
        assert_eq!(q, "My, Game.exe");
        assert!((fps2 - 120.0).abs() < 0.1);
        assert!(parse_presentmon_row("game.exe,1,0x1,NA,0", app, ms).is_none());
        assert!(parse_presentmon_header("Foo,Bar").is_none());
    }

    #[test]
    fn parses_mangohud_last_fps() {
        let log = "fps,frametime,cpu_load\ngpu_load\n60.5,16.5,0,0\n119.8,8.3,0,0\n";
        assert_eq!(parse_mangohud_fps(log), Some(119.8));
        assert_eq!(parse_mangohud_fps("fps,frametime\n"), None);
    }

    #[test]
    fn overlay_config_normalizes() {
        let c = crate::config::OverlayConfig {
            position: "center".into(),
            orientation: "diagonal".into(),
            order: vec!["gpu".into(), "gpu".into(), "xxx".into(), "fps".into()],
            ..Default::default()
        };
        let n = c.normalized();
        assert_eq!(n.position, "top-left");
        assert_eq!(n.orientation, "horizontal");
        assert_eq!(n.order, vec!["gpu", "fps", "cpu", "cpu_temp", "ram", "gpu_temp", "vram"]);
    }

    #[test]
    fn parses_nvidia_temperature() {
        let g = parse_nvidia_ext("12, 345, 8192, 48.62\n").unwrap();
        assert_eq!((g.util, g.used_mb, g.total_mb), (Some(12.0), Some(345), Some(8192)));
        assert!((g.temp_c.unwrap() - 48.62).abs() < 0.01);
        let g2 = parse_nvidia_ext("12, 345, 8192\n").unwrap();
        assert_eq!(g2.temp_c, None);
        let g3 = parse_nvidia_ext("12, 345, 8192, [N/A]\n").unwrap();
        assert_eq!(g3.temp_c, None);
    }

    #[test]
    fn cpu_temp_averages_cores_and_falls_back_to_sensors() {
        let base = std::env::temp_dir().join(format!("gl-ov-temp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let hw = base.join("hwmon");
        let core = hw.join("hwmon0");
        std::fs::create_dir_all(&core).unwrap();
        std::fs::write(core.join("name"), "coretemp").unwrap();
        std::fs::write(core.join("temp1_input"), "62000").unwrap();
        std::fs::write(core.join("temp1_label"), "Package id 0").unwrap();
        std::fs::write(core.join("temp2_input"), "50000").unwrap();
        std::fs::write(core.join("temp2_label"), "Core 0").unwrap();
        std::fs::write(core.join("temp3_input"), "54000").unwrap();
        std::fs::write(core.join("temp3_label"), "Core 1").unwrap();
        // Среднее по ядрам (50 + 54) / 2 = 52, Package 62 не участвует.
        assert_eq!(cpu_temp_from_hwmon_root(&hw), Some(52.0));

        let k10 = hw.join("hwmon1");
        std::fs::create_dir_all(&k10).unwrap();
        std::fs::write(k10.join("name"), "k10temp").unwrap();
        std::fs::write(k10.join("temp1_input"), "48000").unwrap();
        std::fs::write(k10.join("temp2_input"), "51000").unwrap();
        std::fs::remove_dir_all(&core).unwrap();
        // Без ядерных меток: среднее по Tctl/Tdie (48 + 51) / 2 = 49.5.
        assert_eq!(cpu_temp_from_hwmon_root(&hw), Some(49.5));

        let therm = base.join("thermal");
        let tz = therm.join("thermal_zone0");
        std::fs::create_dir_all(&tz).unwrap();
        std::fs::write(tz.join("type"), "x86_pkg_temp").unwrap();
        std::fs::write(tz.join("temp"), "61050").unwrap();
        assert_eq!(cpu_temp_from_thermal_root(&therm), Some(61.05));
        let _ = std::fs::remove_dir_all(&base);
    }
}
