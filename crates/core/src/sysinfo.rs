//! Системная информация для окна «О моей системе»: ОС, железо, память, видео.
//! Всё читается локально (Linux: /proc, /etc/os-release, nvidia-smi, sysfs), без сети.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemInfo {
    pub os_name: String,
    pub kernel: String,
    pub desktop: String,
    pub hostname: String,
    pub cpu_model: String,
    pub cpu_threads: u32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub gpu_name: String,
    pub gpu_vram_mb: u64,
}

/// `PRETTY_NAME="..."` из /etc/os-release.
pub fn parse_os_release(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
            let v = rest.trim().trim_matches('"').trim_matches('\'').trim();
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// `model name : ...` из /proc/cpuinfo.
pub fn parse_cpu_model(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim() == "model name" {
                let v = v.trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// Число логических процессоров по /proc/cpuinfo (счёт строк `processor`).
pub fn parse_cpu_threads(text: &str) -> u32 {
    let n = text
        .lines()
        .filter(|l| l.split(':').next().map(|k| k.trim() == "processor").unwrap_or(false))
        .count();
    n as u32
}

/// MemTotal / MemAvailable (КБ) из /proc/meminfo -> (занято МБ, всего МБ).
pub fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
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

/// `nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits`
/// -> `(имя, VRAM МБ)`. Название может содержать запятые? Нет, делим по последней запятой.
pub fn parse_nvidia_gpu(text: &str) -> Option<(String, u64)> {
    let line = text.lines().find(|l| !l.trim().is_empty())?;
    let (name, vram) = line.rsplit_once(',')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let vram = vram.trim().parse::<u64>().ok()?;
    Some((name.to_string(), vram))
}

fn desktop_name() -> String {
    let de = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let kde_ver = std::env::var("KDE_SESSION_VERSION").unwrap_or_default();
    let upper = de.to_ascii_uppercase();
    let base = if upper.contains("KDE") {
        if kde_ver == "6" {
            "KDE Plasma 6".to_string()
        } else if !kde_ver.is_empty() {
            format!("KDE Plasma {kde_ver}")
        } else {
            "KDE Plasma".to_string()
        }
    } else if !de.trim().is_empty() {
        de.trim().to_string()
    } else {
        "Не определена".to_string()
    };
    let s = session.trim().to_ascii_lowercase();
    match s.as_str() {
        "wayland" => format!("{base} (Wayland)"),
        "x11" => format!("{base} (X11)"),
        _ => base,
    }
}

fn gpu_info() -> (String, u64) {
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("nvidia-smi")
            .args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])
            .output()
        {
            if out.status.success() {
                if let Some(v) = parse_nvidia_gpu(&String::from_utf8_lossy(&out.stdout)) {
                    return v;
                }
            }
        }
        // AMD: /sys/class/drm/card*/device/{mem_info_vram_total,vendor}
        if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if !name.starts_with("card") || name.contains('-') {
                    continue;
                }
                let dev = p.join("device");
                let vendor = std::fs::read_to_string(dev.join("vendor")).unwrap_or_default();
                if vendor.trim() != "0x1002" {
                    continue;
                }
                let vram = std::fs::read_to_string(dev.join("mem_info_vram_total"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .map(|b| b / (1024 * 1024))
                    .unwrap_or(0);
                let model = std::fs::read_to_string(dev.join("product_name"))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "AMD GPU".to_string());
                return (model, vram);
            }
        }
        ("Не определена".to_string(), 0)
    }
    #[cfg(not(target_os = "linux"))]
    {
        ("Не определена".to_string(), 0)
    }
}

/// Собрать системную информацию (локально, быстро).
pub fn collect() -> SystemInfo {
    #[cfg(target_os = "windows")]
    {
        return collect_windows();
    }
    #[cfg(not(target_os = "windows"))]
    {
        collect_linux()
    }
}

#[cfg(not(target_os = "windows"))]
fn collect_linux() -> SystemInfo {
    let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let os_name = parse_os_release(&os_release).unwrap_or_else(|| "Linux".to_string());
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Неизвестно".to_string());
    let hostname = std::fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_else(|| "Неизвестно".to_string());
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let cpu_model = parse_cpu_model(&cpuinfo).unwrap_or_else(|| "Неизвестно".to_string());
    let cpu_threads = parse_cpu_threads(&cpuinfo)
        .max(std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(0))
        .max(1);
    let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let (ram_used_mb, ram_total_mb) = parse_meminfo(&meminfo).unwrap_or((0, 0));
    let (gpu_name, gpu_vram_mb) = gpu_info();
    SystemInfo {
        os_name,
        kernel,
        desktop: desktop_name(),
        hostname,
        cpu_model,
        cpu_threads,
        ram_used_mb,
        ram_total_mb,
        gpu_name,
        gpu_vram_mb,
    }
}

fn json_str(v: &serde_json::Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn json_u64(v: &serde_json::Value, key: &str) -> u64 {
    v.get(key)
        .and_then(|x| x.as_u64().or_else(|| x.as_f64().map(|f| f.max(0.0) as u64)))
        .unwrap_or(0)
}

/// Разбор JSON от PowerShell-скрипта системной информации Windows.
fn parse_windows_sysinfo(text: &str) -> Option<SystemInfo> {
    let v: serde_json::Value = serde_json::from_str(text.trim().trim_start_matches('\u{feff}')).ok()?;
    if !v.is_object() {
        return None;
    }
    let pick = |s: String, fallback: &str| if s.is_empty() { fallback.to_string() } else { s };
    Some(SystemInfo {
        os_name: pick(json_str(&v, "os_name"), "Windows"),
        kernel: pick(json_str(&v, "kernel"), "Неизвестно"),
        desktop: pick(json_str(&v, "desktop"), "Windows"),
        hostname: pick(json_str(&v, "hostname"), "Неизвестно"),
        cpu_model: pick(json_str(&v, "cpu_model"), "Неизвестно"),
        cpu_threads: (json_u64(&v, "cpu_threads") as u32)
            .max(std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(0))
            .max(1),
        ram_used_mb: json_u64(&v, "ram_used_mb"),
        ram_total_mb: json_u64(&v, "ram_total_mb"),
        gpu_name: pick(json_str(&v, "gpu_name"), "Не определена"),
        gpu_vram_mb: json_u64(&v, "gpu_vram_mb"),
    })
}

#[cfg(target_os = "windows")]
fn collect_windows() -> SystemInfo {
    use std::os::windows::process::CommandExt;
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$os = Get-CimInstance Win32_OperatingSystem
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$cpuList = @(Get-CimInstance Win32_Processor)
$cpu = $cpuList | Select-Object -First 1
$threads = ($cpuList | Measure-Object NumberOfLogicalProcessors -Sum).Sum
$gpus = @(Get-CimInstance Win32_VideoController)
$gpu = $gpus | Sort-Object @{ Expression = { if ($_.Name -match 'NVIDIA|GeForce|RTX|GTX|AMD Radeon|Radeon RX') { 0 } elseif ($_.Name -match 'Intel') { 1 } else { 2 } } }, @{ Expression = { [uint64]$_.AdapterRAM }; Descending = $true } | Select-Object -First 1
$build = [int]$os.BuildNumber
$desktop = if ($build -ge 22000) { 'Windows 11' } else { 'Windows 10' }
$osName = [string]$os.Caption
if ($cv.DisplayVersion) { $osName = "$osName $($cv.DisplayVersion)" }
$total = [uint64]$os.TotalVisibleMemorySize
$free = [uint64]$os.FreePhysicalMemory
$used = if ($total -gt $free) { [math]::Round(($total - $free) / 1024) } else { 0 }
$vram = 0
if ($gpu -and $gpu.AdapterRAM) { $vram = [math]::Round([uint64]$gpu.AdapterRAM / 1MB) }
if ($gpu -and $vram -lt 4096) {
  $keys = Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue
  foreach ($k in $keys) {
    $p = Get-ItemProperty $k.PSPath
    if ($p.DriverDesc -eq $gpu.Name -and $p.'HardwareInformation.qwMemorySize') {
      $vram = [math]::Round([uint64]$p.'HardwareInformation.qwMemorySize' / 1MB)
      break
    }
  }
}
[pscustomobject]@{
  os_name = $osName
  kernel = ("Windows NT {0} (build {1})" -f $os.Version, $os.BuildNumber)
  desktop = $desktop
  hostname = [string]$env:COMPUTERNAME
  cpu_model = ([string]$cpu.Name).Trim()
  cpu_threads = [uint32]$threads
  ram_used_mb = [uint64]$used
  ram_total_mb = [uint64][math]::Round($total / 1024)
  gpu_name = [string]$gpu.Name
  gpu_vram_mb = [uint64]$vram
} | ConvertTo-Json -Compress
"#;
    let prelude = "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ";
    let out = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &format!("{prelude}{script}"),
        ])
        .creation_flags(0x08000000)
        .output();
    let mut info = match out {
        Ok(o) if o.status.success() => {
            parse_windows_sysinfo(&String::from_utf8_lossy(&o.stdout)).unwrap_or_default()
        }
        _ => SystemInfo::default(),
    };
    if info.os_name.is_empty() {
        info.os_name = "Windows".to_string();
    }
    if info.kernel.is_empty() {
        info.kernel = "Неизвестно".to_string();
    }
    if info.desktop.is_empty() {
        info.desktop = "Windows".to_string();
    }
    if info.hostname.is_empty() {
        info.hostname = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Неизвестно".to_string());
    }
    if info.cpu_model.is_empty() {
        info.cpu_model = "Неизвестно".to_string();
    }
    if info.ram_total_mb == 0 {
        if let Some((used, total)) = launcher_core_ram_fallback() {
            info.ram_used_mb = used;
            info.ram_total_mb = total;
        }
    }
    // NVIDIA: nvidia-smi даёт точное имя и полный объём VRAM (WMI AdapterRAM ограничен 4 ГБ).
    if let Ok(out) = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])
        .creation_flags(0x08000000)
        .output()
    {
        if out.status.success() {
            if let Some((name, vram)) = parse_nvidia_gpu(&String::from_utf8_lossy(&out.stdout)) {
                info.gpu_name = name;
                info.gpu_vram_mb = vram;
            }
        }
    }
    if info.gpu_name.is_empty() {
        info.gpu_name = "Не определена".to_string();
    }
    info
}

/// Запасной путь для ОЗУ на Windows, если PowerShell не ответил: GlobalMemoryStatusEx.
#[cfg(target_os = "windows")]
fn launcher_core_ram_fallback() -> Option<(u64, u64)> {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct MemStatus {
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
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(lpBuffer: *mut MemStatus) -> i32;
    }
    let mut m = MemStatus {
        dwLength: std::mem::size_of::<MemStatus>() as u32,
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
    let total = m.ullTotalPhys / (1024 * 1024);
    let avail = m.ullAvailPhys / (1024 * 1024);
    Some((total.saturating_sub(avail), total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_os_release() {
        let s = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n";
        assert_eq!(parse_os_release(s).as_deref(), Some("Arch Linux"));
        assert_eq!(parse_os_release("NAME=Arch\n"), None);
    }

    #[test]
    fn parses_cpuinfo() {
        let s = "processor\t: 0\nmodel name\t: Intel(R) Core(TM) i7-13650HX\n\nprocessor\t: 1\nmodel name\t: Intel(R) Core(TM) i7-13650HX\n";
        assert_eq!(parse_cpu_model(s).as_deref(), Some("Intel(R) Core(TM) i7-13650HX"));
        assert_eq!(parse_cpu_threads(s), 2);
    }

    #[test]
    fn parses_meminfo() {
        let s = "MemTotal:       16303328 kB\nMemFree:         2000000 kB\nMemAvailable:    8000000 kB\n";
        assert_eq!(parse_meminfo(s), Some((8108, 15921)));
        assert_eq!(parse_meminfo("MemTotal: 0 kB\n"), None);
    }

    #[test]
    fn parses_nvidia_gpu_line() {
        assert_eq!(
            parse_nvidia_gpu("NVIDIA GeForce RTX 4060 Laptop GPU, 8188\n"),
            Some(("NVIDIA GeForce RTX 4060 Laptop GPU".to_string(), 8188))
        );
        assert_eq!(parse_nvidia_gpu(""), None);
        assert_eq!(parse_nvidia_gpu("broken line"), None);
    }
    #[test]
    fn parses_windows_system_info_json() {
        let j = r#"{"os_name":"Microsoft Windows 11 Pro 23H2","kernel":"Windows NT 10.0.22631 (build 22631)","desktop":"Windows 11","hostname":"WIN-PC","cpu_model":"13th Gen Intel(R) Core(TM) i7-13650HX","cpu_threads":20,"ram_used_mb":6000,"ram_total_mb":16000,"gpu_name":"NVIDIA GeForce RTX 4060 Laptop GPU","gpu_vram_mb":8188}"#;
        let info = parse_windows_sysinfo(j).unwrap();
        assert_eq!(info.os_name, "Microsoft Windows 11 Pro 23H2");
        assert_eq!(info.desktop, "Windows 11");
        assert_eq!(info.hostname, "WIN-PC");
        assert_eq!(info.cpu_model, "13th Gen Intel(R) Core(TM) i7-13650HX");
        assert_eq!(info.cpu_threads, 20);
        assert_eq!(info.ram_used_mb, 6000);
        assert_eq!(info.ram_total_mb, 16000);
        assert_eq!(info.gpu_name, "NVIDIA GeForce RTX 4060 Laptop GPU");
        assert_eq!(info.gpu_vram_mb, 8188);
        assert!(parse_windows_sysinfo("not json").is_none());
        assert!(parse_windows_sysinfo("[1,2,3]").is_none());
    }

}
