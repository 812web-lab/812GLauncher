//! Подготовка окружения (поведение как у Steam): перед установкой/запуском лаунчер
//! проверяет, всё ли есть на компьютере, и сам докачивает недостающее.
//! - движок загрузки Epic (open-source legendary) скачивается автоматически в data_dir/bin;
//! - проверяются вход, Proton (для Epic на Linux), клиент Steam и т.п.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config::Config;
use crate::error::CoreError;
use crate::model::Store;
use crate::net::HttpClient;

/// Версия legendary, используемая как запасной вариант, если GitHub API недоступен.
const LEGENDARY_FALLBACK_TAG: &str = "0.21.1";

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub id: String,
    pub title: String,
    pub ok: bool,
    /// Провал этой проверки останавливает установку/запуск.
    pub fatal: bool,
    pub detail: String,
}

fn exe_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "legendary.exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "legendary"
    }
}

fn asset_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "legendary_windows_x64.exe"
    }
    #[cfg(target_arch = "aarch64")]
    {
        "legendary_linux_arm64"
    }
    #[cfg(all(not(target_os = "windows"), not(target_arch = "aarch64")))]
    {
        "legendary_linux_x64"
    }
}

pub fn bin_dir() -> PathBuf {
    crate::paths::data_dir().join("bin")
}

pub fn bundled_legendary_path() -> PathBuf {
    bin_dir().join(exe_name())
}

fn is_executable_file(p: &Path) -> bool {
    p.is_file() && p.metadata().map(|m| m.len() > 0).unwrap_or(false)
}

/// Ищет legendary: путь из конфига, потом в PATH, потом скачанный лаунчером.
pub fn legendary_path(cfg: &Config) -> Option<PathBuf> {
    let explicit = cfg.epic.legendary_bin.trim();
    if !explicit.is_empty() && explicit != "legendary" {
        let p = PathBuf::from(explicit);
        if is_executable_file(&p) {
            return Some(p);
        }
    }
    // Сначала встроенный legendary, разложенный из ресурсов лаунчера (работает из коробки
    // даже если в PATH нет системы/другой версии), затем PATH.
    let bundled = bundled_legendary_path();
    if is_executable_file(&bundled) {
        return Some(bundled);
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["legendary", "legendary.exe"] {
                let p = dir.join(name);
                if is_executable_file(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Возвращает URL ассета legendary: спрашивает последний релиз на GitHub,
/// при недоступности API берёт запасную версию.
fn legendary_asset_url(http: &dyn HttpClient) -> String {
    let api = "https://api.github.com/repos/legendary-gl/legendary/releases/latest";
    if let Ok(text) = http.get(api) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(assets) = v.get("assets").and_then(|a| a.as_array()) {
                for a in assets {
                    if a.get("name").and_then(|n| n.as_str()) == Some(asset_name()) {
                        if let Some(url) = a.get("browser_download_url").and_then(|u| u.as_str()) {
                            return url.to_string();
                        }
                    }
                }
            }
        }
    }
    format!(
        "https://github.com/legendary-gl/legendary/releases/download/{LEGENDARY_FALLBACK_TAG}/{ASSET}",
        ASSET = asset_name()
    )
}

/// Скачивает legendary в data_dir/bin, если его ещё нет. Возвращает путь к бинарю.
pub fn ensure_legendary(http: &dyn HttpClient) -> Result<PathBuf, CoreError> {
    let dest = bundled_legendary_path();
    if is_executable_file(&dest) {
        return Ok(dest);
    }
    let dir = bin_dir();
    std::fs::create_dir_all(&dir)?;
    let url = legendary_asset_url(http);
    let bytes = http
        .get_bytes(&url)
        .map_err(|e| CoreError::new(format!("не удалось скачать движок загрузки Epic: {e}")))?;
    if bytes.len() < 100_000 {
        return Err(CoreError::new("скачанный движок загрузки Epic повреждён (файл слишком мал)"));
    }
    let tmp = dir.join(format!("{}.part", exe_name()));
    std::fs::write(&tmp, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&tmp, &dest)?;
    Ok(dest)
}

/// Проверка окружения перед установкой/запуском. Недостающее по возможности чинится.
pub fn preflight(store: Store, action: &str, cfg: &Config, http: &dyn HttpClient) -> Vec<Check> {
    let mut out = Vec::new();
    match store {
        Store::Epic => {
            // 1. Вход
            out.push(Check {
                id: "epic-login".into(),
                title: "Вход в Epic Games".into(),
                ok: cfg.epic.authorized(),
                fatal: true,
                detail: if cfg.epic.authorized() {
                    "сессия есть".into()
                } else {
                    "войдите через Epic в настройках".into()
                },
            });
            // 2. Движок загрузки: есть или скачивается
            let engine = match ensure_legendary(http) {
                Ok(p) => (true, format!("готов: {}", p.display())),
                Err(e) => (false, e.to_string()),
            };
            out.push(Check {
                id: "epic-engine".into(),
                title: "Движок загрузки Epic Games".into(),
                ok: engine.0,
                fatal: true,
                detail: engine.1,
            });
            // 3. Запуск на Linux: нужен Proton из Steam
            #[cfg(target_os = "linux")]
            if action == "launch" {
                let wine = crate::proton::resolve_wine(cfg);
                out.push(Check {
                    id: "epic-proton".into(),
                    title: "Proton для запуска (Linux)".into(),
                    ok: wine.is_some(),
                    fatal: true,
                    detail: match wine {
                        Some(w) => format!("wine: {}", w.display()),
                        None => "не найден Proton: установите Proton в Steam или выберите в настройках".into(),
                    },
                });
            }
        }
        Store::Steam => {
            out.push(Check {
                id: "steam-client".into(),
                title: "Клиент Steam".into(),
                ok: steam_client_found(),
                fatal: false,
                detail: if steam_client_found() {
                    "клиент найден".into()
                } else {
                    "клиент Steam не найден: установка и запуск идут через steam://".into()
                },
            });
        }
        Store::Battlenet => {
            let db = crate::providers::battlenet::BattlenetProvider::db_path(cfg);
            out.push(Check {
                id: "bnet-client".into(),
                title: "Клиент Battle.net".into(),
                ok: db.is_some(),
                fatal: false,
                detail: match db {
                    Some(p) => format!("библиотека: {}", p.display()),
                    None => "клиент Battle.net не установлен на этом компьютере".into(),
                },
            });
        }
    }
    let _ = action;
    out
}

fn steam_client_found() -> bool {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["steam", "steam.exe"] {
                if dir.join(name).is_file() {
                    return true;
                }
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").unwrap_or_default();
        let p = PathBuf::from(&home).join(".local/share/Steam/steam.sh");
        if p.is_file() {
            return true;
        }
    }
    false
}

/// Краткое описание проваленных проверок (для ошибки).
pub fn failures_text(checks: &[Check]) -> Option<String> {
    let bad: Vec<String> = checks
        .iter()
        .filter(|c| !c.ok && c.fatal)
        .map(|c| format!("{}: {}", c.title, c.detail))
        .collect();
    (!bad.is_empty()).then(|| bad.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct FakeHttp(Vec<u8>);
    impl HttpClient for FakeHttp {
        fn get(&self, _url: &str) -> Result<String, CoreError> {
            Err(CoreError::new("offline"))
        }
        fn get_bytes(&self, _url: &str) -> Result<Vec<u8>, CoreError> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn ensure_legendary_downloads_once() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-boot-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);

        let http = FakeHttp(vec![7u8; 200_000]);
        let p1 = ensure_legendary(&http).unwrap();
        assert!(p1.is_file());
        assert_eq!(p1, bundled_legendary_path());
        // второй вызов не качает заново (файл уже есть)
        struct PanicHttp;
        impl HttpClient for PanicHttp {
            fn get(&self, _u: &str) -> Result<String, CoreError> {
                panic!("не должен скачивать повторно")
            }
        }
        let p2 = ensure_legendary(&PanicHttp).unwrap();
        assert_eq!(p1, p2);

        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn too_small_download_is_rejected() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-boot2-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        let http = FakeHttp(vec![1u8; 10]);
        assert!(ensure_legendary(&http).is_err());
        assert!(!bundled_legendary_path().exists());
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preflight_reports_missing_epic_login() {
        let cfg = Config::default();
        let http = FakeHttp(vec![0u8; 10]);
        let checks = preflight(Store::Epic, "install", &cfg, &http);
        assert!(checks.iter().any(|c| c.id == "epic-login" && !c.ok));
        assert!(checks.iter().any(|c| c.id == "epic-engine"));
    }
}
