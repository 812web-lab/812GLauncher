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
}
