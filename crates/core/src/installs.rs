//! Состояние установок игр: прогресс legendary (процент, размер, скачано, скорость
//! загрузки и записи на диск, ETA), ошибки и ограничение скорости загрузки.
//! Файл: data_dir/installs.json, ключ "store:id".

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstallState {
    pub store: String,
    pub id: String,
    pub title: String,
    /// "starting" | "downloading" | "installing" | "verifying" | "done" | "error" | "cancelled"
    pub state: String,
    /// Вид фоновой задачи: "install" | "verify" | "uninstall".
    #[serde(default)]
    pub kind: String,
    /// PID процесса legendary (для паузы и отмены; 0 = нет).
    #[serde(default)]
    pub pid: u32,
    /// Пауза (процессу отправлен SIGSTOP).
    #[serde(default)]
    pub paused: bool,
    pub percent: f32,
    /// Последняя строка прогресса или текст ошибки.
    pub message: String,
    /// Размер после установки, МиБ («Install size»).
    pub install_size_mb: f64,
    /// Размер загрузки, МиБ («Download size»).
    pub download_size_mb: f64,
    /// Сколько уже скачано, МиБ («Downloaded»).
    pub downloaded_mb: f64,
    /// Скорость загрузки, МиБ/с (raw).
    pub download_speed_mbps: f64,
    /// Скорость записи на диск, МиБ/с.
    pub disk_write_mbps: f64,
    /// Осталось времени, «HH:MM:SS».
    pub eta: String,
    /// Ограничение скорости, МиБ/с (0 = без ограничения).
    pub speed_limit_mbps: f64,
    pub updated: i64,
}

impl InstallState {
    pub fn active(&self) -> bool {
        matches!(self.state.as_str(), "starting" | "downloading" | "installing" | "verifying")
    }
}

pub fn path() -> std::path::PathBuf {
    crate::paths::data_dir().join("installs.json")
}

pub fn load() -> BTreeMap<String, InstallState> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save(map: &BTreeMap<String, InstallState>) -> Result<(), CoreError> {
    let p = path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(map)?)?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

pub fn key(store_id: &str, id: &str) -> String {
    format!("{store_id}:{id}")
}

pub fn set(st: InstallState) -> Result<(), CoreError> {
    let mut map = load();
    map.insert(key(&st.store, &st.id), st);
    save(&map)
}

/// Все состояния (для UI-опроса).
pub fn all() -> Vec<InstallState> {
    load().into_values().collect()
}

/// Пауза фоновой задачи: SIGSTOP процессу legendary.
pub fn pause(k: &str) -> Result<(), CoreError> {
    let mut map = load();
    let st = map.get_mut(k).ok_or_else(|| CoreError::new("нет активной задачи для этой игры"))?;
    if st.pid == 0 {
        return Err(CoreError::new("процесс задачи не найден"));
    }
    #[cfg(unix)]
    signal(st.pid, "STOP");
    st.paused = true;
    st.message = "пауза".into();
    st.updated = crate::playtime::now_epoch();
    save(&map)
}

/// Продолжить после паузы: SIGCONT.
pub fn resume(k: &str) -> Result<(), CoreError> {
    let mut map = load();
    let st = map.get_mut(k).ok_or_else(|| CoreError::new("нет активной задачи для этой игры"))?;
    if st.pid == 0 {
        return Err(CoreError::new("процесс задачи не найден"));
    }
    #[cfg(unix)]
    signal(st.pid, "CONT");
    st.paused = false;
    st.message = "продолжение...".into();
    st.updated = crate::playtime::now_epoch();
    save(&map)
}

/// Отмена задачи: SIGTERM процессу legendary, состояние «cancelled» (поток-ожидатель его не перезапишет).
pub fn cancel(k: &str) -> Result<(), CoreError> {
    let mut map = load();
    let st = map.get_mut(k).ok_or_else(|| CoreError::new("нет активной задачи для этой игры"))?;
    let pid = st.pid;
    // Сначала фиксируем «cancelled» на диске, потом шлём сигнал: иначе поток-ожидатель
    // может успеть записать state=error между сигналом и сохранением.
    st.paused = false;
    st.pid = 0;
    st.state = "cancelled".into();
    st.message = "отменено".into();
    st.download_speed_mbps = 0.0;
    st.disk_write_mbps = 0.0;
    st.eta.clear();
    st.updated = crate::playtime::now_epoch();
    save(&map)?;
    if pid != 0 {
        #[cfg(unix)]
        {
            // снимаем возможную паузу и завершаем процесс
            signal(pid, "CONT");
            signal(pid, "TERM");
        }
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    Ok(())
}

/// Число перед первой '%' в строке.
pub fn parse_percent(line: &str) -> Option<f32> {
    let pct = line.find('%')?;
    let head = &line[..pct];
    let num_start = head
        .rfind(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(|i| i + 1)
        .unwrap_or(0);
    let num = &head[num_start..];
    if num.is_empty() {
        return None;
    }
    num.parse::<f32>().ok().map(|v| v.clamp(0.0, 100.0))
}

/// Первое число, встречающееся в строке после метки (например "Downloaded: 123.45 MiB").
fn number_after(line: &str, marker: &str) -> Option<f64> {
    let idx = line.find(marker)?;
    let rest = &line[idx + marker.len()..];
    let mut num = String::new();
    let mut started = false;
    for c in rest.chars() {
        if c.is_ascii_digit() || c == '.' {
            num.push(c);
            started = true;
        } else if started {
            break;
        } else if c == ' ' || c == '\t' {
            continue;
        } else {
            break;
        }
    }
    num.parse::<f64>().ok()
}

/// Все числа, за которыми сразу идёт единица (например "MiB/s").
/// "+ Download - 12.34 MiB/s (raw) / 15.00 MiB/s (decompressed)" -> [12.34, 15.0]
fn numbers_before_unit(line: &str, unit: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(pos) = rest.find(unit) {
        let mut head = &rest[..pos];
        head = head.trim_end();
        let num_start = head
            .rfind(|c: char| !(c.is_ascii_digit() || c == '.'))
            .map(|i| i + 1)
            .unwrap_or(0);
        if let Ok(v) = head[num_start..].parse::<f64>() {
            out.push(v);
        }
        rest = &rest[pos + unit.len()..];
    }
    out
}

/// Применяет строку вывода legendary к состоянию. Возвращает true, если что-то изменилось.
pub fn apply_line(st: &mut InstallState, line: &str) -> bool {
    let text = line.trim();
    if text.is_empty() {
        return false;
    }
    let mut changed = false;

    if text.contains("Install size:") {
        if let Some(v) = number_after(text, "Install size:") {
            st.install_size_mb = v;
            changed = true;
        }
    }
    if text.contains("Download size:") {
        if let Some(v) = number_after(text, "Download size:") {
            st.download_size_mb = v;
            changed = true;
        }
    }
    if text.to_lowercase().contains("verif") {
        if st.state != "verifying" {
            st.state = "verifying".into();
            changed = true;
        }
    }
    if text.contains("Progress:") {
        if let Some(p) = parse_percent(text) {
            st.percent = p;
            if st.state != "verifying" {
                st.state = if p >= 99.9 { "installing".into() } else { "downloading".into() };
            }
            changed = true;
        }
        if let Some(idx) = text.find("ETA:") {
            let eta: String = text[idx + 4..].trim().chars().take(8).collect();
            if !eta.is_empty() {
                st.eta = eta;
                changed = true;
            }
        }
    } else if let Some(p) = parse_percent(text) {
        // другие строки с процентом (старый прогресс-бар, верификация)
        st.percent = p;
        if st.state == "starting" || st.state.is_empty() {
            st.state = "downloading".into();
        }
        changed = true;
    }
    if text.contains("Downloaded:") {
        if let Some(v) = number_after(text, "Downloaded:") {
            if (v - st.downloaded_mb).abs() > 0.0001 {
                st.downloaded_mb = v;
                changed = true;
            }
        }
    }
    if text.contains("+ Download") {
        let speeds = numbers_before_unit(text, "MiB/s");
        if let Some(raw) = speeds.first() {
            st.download_speed_mbps = *raw;
            changed = true;
        }
    }
    if text.contains("+ Disk") {
        let speeds = numbers_before_unit(text, "MiB/s");
        if let Some(w) = speeds.first() {
            st.disk_write_mbps = *w;
            changed = true;
        }
    }
    if changed {
        st.updated = crate::playtime::now_epoch();
        st.message = text.chars().take(200).collect();
    }
    changed
}

/// Файл лога установки: data_dir/install-logs/<store>_<id>.log (все строки legendary).
pub fn install_log_path(store: &str, id: &str) -> std::path::PathBuf {
    let safe: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '_' })
        .collect();
    crate::paths::data_dir().join("install-logs").join(format!("{store}_{safe}.log"))
}

fn log_line(log: &Arc<Mutex<std::fs::File>>, stream: &str, line: &str) {
    use std::io::Write as _;
    if let Ok(mut f) = log.lock() {
        let _ = writeln!(f, "[{stream}] {line}");
    }
}

fn update_line(k: &str, title: &str, line: &str) {
    let text = line.trim();
    if text.is_empty() {
        return;
    }
    let mut map = load();
    let entry = map.entry(k.to_string()).or_insert_with(|| InstallState {
        store: k.split(':').next().unwrap_or("").to_string(),
        id: k.splitn(2, ':').nth(1).unwrap_or("").to_string(),
        title: title.to_string(),
        state: "downloading".into(),
        ..Default::default()
    });
    if apply_line(entry, text) {
        let _ = save(&map);
    }
}

#[cfg(unix)]
fn signal(pid: u32, sig: &str) {
    // kill -STOP / kill -CONT: пауза процесса загрузчика для ограничения скорости.
    let _ = Command::new("kill")
        .arg(format!("-{sig}"))
        .arg(pid.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Запускает установку в фоне (легендари с пайпами), пишет прогресс в installs.json.
/// speed_limit_mbps > 0 (только Unix): загрузчик периодически ставится на паузу
/// (SIGSTOP/SIGCONT), чтобы средняя скорость не превышала лимит.
pub fn spawn_install(
    store: &str,
    id: &str,
    title: &str,
    program: &str,
    args: Vec<String>,
    speed_limit_mbps: f64,
) -> Result<u32, CoreError> {
    spawn_task(store, id, title, "install", program, args, speed_limit_mbps)
}

/// Универсальная фоновая задача legendary с перехватом вывода: install | verify | uninstall.
pub fn spawn_task(
    store: &str,
    id: &str,
    title: &str,
    kind: &str,
    program: &str,
    args: Vec<String>,
    speed_limit_mbps: f64,
) -> Result<u32, CoreError> {
    let k = key(store, id);
    let start_msg = match kind {
        "verify" => "проверка файлов...",
        "uninstall" => "удаление...",
        _ => "подготовка установки...",
    };
    let start_state = if kind == "verify" { "verifying" } else { "starting" };
    set(InstallState {
        store: store.to_string(),
        id: id.to_string(),
        title: title.to_string(),
        state: start_state.into(),
        kind: kind.to_string(),
        percent: 0.0,
        message: start_msg.into(),
        speed_limit_mbps: if kind == "install" { speed_limit_mbps.max(0.0) } else { 0.0 },
        updated: crate::playtime::now_epoch(),
        ..Default::default()
    })?;

    let mut child = Command::new(program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| CoreError::new(format!("не удалось запустить {program}: {e}")))?;
    let pid = child.id();
    let done = Arc::new(AtomicBool::new(false));
    // Запоминаем PID в состоянии (нужен кнопкам паузы/отмены).
    {
        let mut map = load();
        if let Some(e) = map.get_mut(&k) {
            e.pid = pid;
            let _ = save(&map);
        }
    }

    // Ограничение скорости (Unix): измеряем скорость по «Downloaded:» и прижимаем паузами.
    #[cfg(unix)]
    if kind == "install" && speed_limit_mbps > 0.5 {
        let limit = speed_limit_mbps;
        let key_c = k.clone();
        let done_c = done.clone();
        std::thread::spawn(move || {
            let mut last_t = std::time::Instant::now();
            let mut last_dl = 0.0f64;
            let mut paused = false;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(400));
                if done_c.load(Ordering::Relaxed) {
                    if paused {
                        signal(pid, "CONT");
                    }
                    break;
                }
                let Some(st) = load().get(&key_c).cloned() else { continue };
                let dl = st.downloaded_mb;
                let dt = last_t.elapsed().as_secs_f64().max(0.001);
                if st.paused {
                    last_t = std::time::Instant::now();
                    last_dl = dl;
                    continue;
                }
                if st.state != "downloading" || dl <= 0.0 {
                    last_t = std::time::Instant::now();
                    last_dl = dl;
                    if st.state != "downloading" && paused {
                        signal(pid, "CONT");
                        paused = false;
                    }
                    continue;
                }
                let rate = (dl - last_dl).max(0.0) / dt;
                last_t = std::time::Instant::now();
                last_dl = dl;
                if paused {
                    // окно уже включало паузу: снимаем паузу и измеряем заново
                    signal(pid, "CONT");
                    paused = false;
                    continue;
                }
                if rate > limit * 1.05 {
                    let frac = (1.0 - limit / rate).clamp(0.05, 0.75);
                    let pause = std::time::Duration::from_secs_f64(0.4 * frac);
                    signal(pid, "STOP");
                    paused = true;
                    std::thread::sleep(pause);
                    signal(pid, "CONT");
                    paused = false;
                    last_t = std::time::Instant::now();
                    last_dl = load().get(&key_c).map(|s| s.downloaded_mb).unwrap_or(last_dl);
                }
            }
        });
    }
    #[cfg(not(unix))]
    let _ = &done;

    // Лог установки на диске (сбрасывается при каждом запуске).
    let log_path = install_log_path(store, id);
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let log_file = std::fs::File::create(&log_path)
        .map(|f| Arc::new(Mutex::new(f)))
        .ok();

    let out = child.stdout.take();
    let err = child.stderr.take();
    let errs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let k1 = k.clone();
    let t1 = title.to_string();
    let log1 = log_file.clone();
    let h_out = std::thread::spawn(move || {
        if let Some(o) = out {
            for line in BufReader::new(o).lines().map_while(Result::ok) {
                if let Some(l) = &log1 {
                    log_line(l, "out", &line);
                }
                update_line(&k1, &t1, &line);
            }
        }
    });

    let k2 = k.clone();
    let t2 = title.to_string();
    let errs2 = errs.clone();
    let log2 = log_file.clone();
    let h_err = std::thread::spawn(move || {
        if let Some(e) = err {
            for line in BufReader::new(e).lines().map_while(Result::ok) {
                if let Some(l) = &log2 {
                    log_line(l, "err", &line);
                }
                update_line(&k2, &t2, &line);
                if let Ok(mut v) = errs2.lock() {
                    if v.len() >= 40 {
                        v.remove(0);
                    }
                    v.push(line);
                }
            }
        }
    });

    let store_owned = store.to_string();
    let id_owned = id.to_string();
    let title_owned = title.to_string();
    let kind_owned = kind.to_string();
    let done_f = done.clone();
    std::thread::spawn(move || {
        let _ = h_out.join();
        let _ = h_err.join();
        let status = child.wait();
        done_f.store(true, Ordering::Relaxed);
        let ok = matches!(&status, Ok(s) if s.success());
        let ok_msg = match kind_owned.as_str() {
            "uninstall" => "удалено",
            "verify" => "проверка завершена",
            _ => "установлено",
        };
        let (state, message) = if ok {
            ("done".to_string(), ok_msg.to_string())
        } else {
            let detail = errs
                .lock()
                .map(|v| {
                    v.iter()
                        .rev()
                        .find(|l| !l.trim().is_empty())
                        .cloned()
                        .unwrap_or_default()
                })
                .unwrap_or_default();
            let code = match &status {
                Ok(s) => s.code().map(|c| c.to_string()).unwrap_or_else(|| "сигнал".into()),
                Err(e) => e.to_string(),
            };
            ("error".to_string(), format!("код {code}: {}", detail.chars().take(300).collect::<String>()))
        };
        let mut map = load();
        let entry = map.entry(key(&store_owned, &id_owned)).or_default();
        entry.store = store_owned;
        entry.id = id_owned;
        entry.title = title_owned;
        entry.kind = kind_owned;
        entry.pid = 0;
        entry.paused = false;
        entry.download_speed_mbps = 0.0;
        entry.disk_write_mbps = 0.0;
        entry.eta = String::new();
        // Отменённую задачу поток-ожидатель не перезаписывает.
        if entry.state != "cancelled" {
            entry.state = state;
            entry.percent = if ok { 100.0 } else { entry.percent };
            entry.message = message;
            if ok {
                entry.install_size_mb = entry.install_size_mb.max(entry.download_size_mb);
            }
        }
        entry.updated = crate::playtime::now_epoch();
        let _ = save(&map);
    });

    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legendary_progress_lines() {
        assert_eq!(parse_percent("[####    ] 12.34% (123.45 / 1000.00 MiB) [12.3 MiB/s] [ETA: 01:10]"), Some(12.34));
        assert_eq!(parse_percent("Downloading 100.0%"), Some(100.0));
        assert_eq!(parse_percent("INFO: no percent here"), None);
        assert_eq!(parse_percent("12%"), Some(12.0));
    }

    #[test]
    fn applies_legendary_manager_lines() {
        let mut st = InstallState::default();
        apply_line(&mut st, "[cli] INFO: Install size: 30000.00 MiB");
        assert_eq!(st.install_size_mb, 30000.0);
        apply_line(&mut st, "[cli] INFO: Download size: 20000.00 MiB (Compression savings: 33.3%)");
        assert_eq!(st.download_size_mb, 20000.0);
        apply_line(
            &mut st,
            "[cli] INFO: = Progress: 12.34% (1234/10000), Running for 00:01:23, ETA: 00:05:00",
        );
        assert_eq!(st.percent, 12.34);
        assert_eq!(st.eta, "00:05:00");
        assert_eq!(st.state, "downloading");
        apply_line(&mut st, "[cli] INFO:  - Downloaded: 2469.12 MiB, Written: 2500.00 MiB");
        assert_eq!(st.downloaded_mb, 2469.12);
        apply_line(
            &mut st,
            "[cli] INFO:  + Download\t- 25.50 MiB/s (raw) / 23.10 MiB/s (decompressed)",
        );
        assert_eq!(st.download_speed_mbps, 25.5);
        apply_line(&mut st, "[cli] INFO:  + Disk\t- 22.75 MiB/s (write) / 40.00 MiB/s (read)");
        assert_eq!(st.disk_write_mbps, 22.75);
    }

    #[test]
    #[cfg(unix)]
    fn cancel_marks_task_cancelled_and_kills_process() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-installs-cancel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        // Простой одиночный процесс без оболочки: оболочка может оставить дочерний sleep,
        // который держит pipes открытыми и не даёт waiter-потоку забрать zombie.
        let pid = spawn_task("epic", "CancelMe", "Cancel Me", "install", "sleep", vec!["30".into()], 0.0).unwrap();
        for _ in 0..60 {
            if load().get("epic:CancelMe").map(|s| s.pid) == Some(pid) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        cancel("epic:CancelMe").unwrap();
        // Ждём, пока процесс действительно исчезнет из /proc: на медленном CI
        // и при переиспользовании PID-таблицы 500 мс может не хватить.
        let mut gone = false;
        for _ in 0..100 {
            if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
                gone = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let st = load().get("epic:CancelMe").cloned().unwrap();
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(st.state, "cancelled");
        assert_eq!(st.message, "отменено");
        assert!(gone, "процесс legendary должен быть завершён");
    }

    #[test]
    fn state_file_roundtrip() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-installs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        set(InstallState {
            store: "epic".into(),
            id: "Fortnite".into(),
            title: "Fortnite".into(),
            state: "downloading".into(),
            percent: 5.5,
            message: "5.5%".into(),
            download_speed_mbps: 12.5,
            disk_write_mbps: 10.0,
            downloaded_mb: 555.0,
            ..Default::default()
        })
        .unwrap();
        let all = all();
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "Fortnite");
        assert!(all[0].active());
        assert_eq!(all[0].percent, 5.5);
        assert_eq!(all[0].download_speed_mbps, 12.5);
    }

    #[test]
    #[cfg(unix)]
    fn spawn_install_tracks_progress_and_finishes() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-installs-spawn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);

        spawn_install(
            "epic",
            "TestGame",
            "Test Game",
            "sh",
            vec![
                "-c".into(),
                "echo '= Progress: 50.00% (1/2), ETA: 00:00:10'; echo ' - Downloaded: 10.50 MiB'; echo ' + Download - 20.00 MiB/s (raw) / 18.00 MiB/s'; echo ' + Disk - 15.00 MiB/s (write)'; sleep 0.3".into(),
            ],
            0.0,
        )
        .unwrap();

        let mut seen_percent = 0.0f32;
        let mut seen_dl = 0.0f64;
        let mut seen_speed = 0.0f64;
        let mut seen_disk = 0.0f64;
        let mut final_state = String::new();
        for _ in 0..100 {
            if let Some(st) = load().get("epic:TestGame") {
                if st.state == "downloading" && st.percent > seen_percent {
                    seen_percent = st.percent;
                    seen_dl = st.downloaded_mb;
                    seen_speed = st.download_speed_mbps;
                    seen_disk = st.disk_write_mbps;
                }
                if st.state == "done" || st.state == "error" {
                    final_state = st.state.clone();
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(seen_percent, 50.0);
        assert!((seen_dl - 10.5).abs() < 0.001);
        assert!((seen_speed - 20.0).abs() < 0.001);
        assert!((seen_disk - 15.0).abs() < 0.001);
        assert_eq!(final_state, "done");
    }
}
