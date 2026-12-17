//! Учёт игрового времени, когда магазин его не отдаёт (Epic, Battle.net).
//! Лаунчер записывает сессию при запуске игры и раз в 15 секунд проверяет,
//! жив ли процесс игры. Когда процесс завершился, время добавляется в счётчик.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

const GRACE_SECONDS: i64 = 25;
const MIN_SESSION_SECONDS: i64 = 10;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaytimeData {
    /// "store:id" -> накопленные секунды
    #[serde(default)]
    pub tracked: BTreeMap<String, u64>,
    /// Активные сессии: "store:id" -> сессия
    #[serde(default)]
    pub sessions: BTreeMap<String, Session>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub started: i64,
    pub last_seen: i64,
    /// Поисковое слово для процесса игры (часть пути установки или название).
    pub keyword: String,
}

pub fn path() -> PathBuf {
    crate::paths::data_dir().join("playtime.json")
}

pub fn load() -> PlaytimeData {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save(data: &PlaytimeData) -> Result<(), CoreError> {
    let p = path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(p, serde_json::to_string_pretty(data)?)?;
    Ok(())
}

pub fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Ключ поиска процесса игры: имя папки установки, иначе первые слова названия.
pub fn keyword_for(install_path: Option<&str>, title: &str) -> String {
    if let Some(p) = install_path {
        let norm = p.replace('\\', "/");
        if let Some(base) = norm.trim_end_matches('/').rsplit('/').next() {
            let base = base.trim().to_lowercase();
            if base.len() >= 4 {
                return base;
            }
        }
    }
    title.trim().to_lowercase()
}

/// Старт сессии при запуске игры (перезаписывает активную сессию этой игры).
pub fn session_start(key: &str, keyword: &str, now: i64) -> Result<(), CoreError> {
    let kw = keyword.trim().to_lowercase();
    if kw.len() < 3 {
        return Ok(());
    }
    let mut data = load();
    // если сессия уже была (повторный запуск) — закрываем её и учитываем время
    if data.sessions.contains_key(key) {
        tick_with(now, process_alive);
        data = load();
    }
    data.sessions.insert(key.to_string(), Session { started: now, last_seen: now, keyword: kw });
    save(&data)
}

/// Один тик монитора: обновляет живые сессии и закрывает завершённые.
/// Возвращает список завершённых сессий (ключ, добавленные секунды).
pub fn tick_with(now: i64, alive: impl Fn(&str) -> bool) -> Vec<(String, u64)> {
    let mut data = load();
    let keys: Vec<String> = data.sessions.keys().cloned().collect();
    let mut finished = Vec::new();
    for key in keys {
        let s = match data.sessions.get(&key) {
            Some(s) => s.clone(),
            None => continue,
        };
        if alive(&s.keyword) {
            if let Some(m) = data.sessions.get_mut(&key) {
                m.last_seen = now.max(m.last_seen);
            }
        } else if now - s.started >= GRACE_SECONDS || s.last_seen > s.started {
            let end = s.last_seen.max(s.started + MIN_SESSION_SECONDS).min(now);
            let added = (end - s.started).max(0) as u64;
            if added > 0 {
                *data.tracked.entry(key.clone()).or_insert(0) += added;
            }
            data.sessions.remove(&key);
            finished.push((key, added));
        }
    }
    if !finished.is_empty() || !data.sessions.is_empty() {
        let _ = save(&data);
    }
    finished
}

/// Тик монитора с реальной проверкой процессов.
pub fn tick_now() -> Vec<(String, u64)> {
    tick_with(now_epoch(), process_alive)
}

/// Жив ли процесс, в командной строке которого встречается keyword.
pub fn process_alive(_keyword: &str) -> bool {
    let keyword = _keyword.trim().to_lowercase();
    if keyword.len() < 3 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        let Ok(entries) = std::fs::read_dir("/proc") else { return false };
        let me = std::process::id().to_string();
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.chars().all(|c| c.is_ascii_digit()) || name == me {
                continue;
            }
            let cmdline = e.path().join("cmdline");
            if let Ok(bytes) = std::fs::read(cmdline) {
                let text = String::from_utf8_lossy(&bytes).replace('\0', " ").to_lowercase();
                if !text.is_empty() && text.contains(&keyword) {
                    return true;
                }
            }
        }
        false
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("tasklist")
            .args(["/FO", "CSV", "/NH"])
            .creation_flags(0x08000000) // CREATE_NO_WINDOW: не мигать консолью на каждом тике
            .output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&keyword),
            Err(_) => false,
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

/// Накопленные лаунчером минуты для игры.
pub fn tracked_minutes(data: &PlaytimeData, key: &str) -> Option<u64> {
    data.tracked.get(key).filter(|&&s| s > 0).map(|&s| s / 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn with_temp_home<T>(f: impl FnOnce(&std::path::Path) -> T) -> T {
        let _guard = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "gl-playtime-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        let r = f(&dir);
        std::env::remove_var("812GLAUNCHER_HOME");
        r
    }

    #[test]
    fn keyword_from_path_or_title() {
        assert_eq!(keyword_for(Some("/games/Path of Exile 2"), "Path of Exile 2"), "path of exile 2");
        assert_eq!(keyword_for(Some("C:\\Games\\Overwatch"), "Overwatch"), "overwatch");
        assert_eq!(keyword_for(None, "Diablo IV"), "diablo iv");
    }

    #[test]
    fn session_counts_while_alive_and_finishes() {
        with_temp_home(|_| {
            session_start("epic:Sugar", "sugar", 1000).unwrap();
            // процесс жив спустя 60 секунд
            let fin = tick_with(1060, |_| true);
            assert!(fin.is_empty());
            // процесс завершился к 1200
            let fin = tick_with(1200, |_| false);
            assert_eq!(fin.len(), 1);
            assert_eq!(fin[0].0, "epic:Sugar");
            assert_eq!(fin[0].1, 60); // last_seen 1060 - started 1000
            let data = load();
            assert_eq!(tracked_minutes(&data, "epic:Sugar"), Some(1));
            assert!(data.sessions.is_empty());
        });
    }

    #[test]
    fn never_seen_process_still_adds_minimum_after_grace() {
        with_temp_home(|_| {
            session_start("battlenet:wow", "wow", 5000).unwrap();
            // раньше grace-периода сессия не закрывается
            assert!(tick_with(5010, |_| false).is_empty());
            let fin = tick_with(5100, |_| false);
            assert_eq!(fin.len(), 1);
            assert_eq!(fin[0].1, 10); // MIN_SESSION_SECONDS
        });
    }
}
