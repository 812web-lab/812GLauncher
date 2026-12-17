//! Автообновление 812GLauncher.
//!
//! Исходники живут в приватном репозитории, а готовые сборки (AppImage и exe)
//! публикуются в отдельном публичном репозитории релизов. Манифест
//! `latest.json` лежит в последнем релизе этого репозитория.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::CoreError;
use crate::net::HttpClient;

/// Публичный репозиторий только с бинарными релизами (без исходников).
pub const RELEASES_REPO: &str = "812web-lab/812GLauncher";
/// Манифест последнего релиза.
pub const MANIFEST_URL: &str =
    "https://github.com/812web-lab/812GLauncher/releases/latest/download/latest.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateAsset {
    #[serde(default)]
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateAssets {
    #[serde(default)]
    pub linux_appimage: Option<UpdateAsset>,
    #[serde(default)]
    pub windows_exe: Option<UpdateAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateManifest {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub pub_date: String,
    #[serde(default)]
    pub assets: UpdateAssets,
}

/// Результат проверки обновлений для UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheck {
    pub current_version: String,
    pub latest_version: String,
    /// Есть ли версия новее установленной.
    pub available: bool,
    pub notes: String,
    pub pub_date: String,
    /// Файл для текущей ОС (может отсутствовать, если сборки для ОС ещё нет).
    pub asset: Option<UpdateAsset>,
}

/// Части версии до первого нецифрового символа: "v0.1.2-beta" -> [0, 1, 2].
fn version_parts(v: &str) -> Vec<u64> {
    let core = v.trim().trim_start_matches(['v', 'V']);
    let core = core.split(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or("");
    let mut parts: Vec<u64> = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect();
    while parts.len() < 3 {
        parts.push(0);
    }
    parts
}

/// Сравнение версий по числам (0.1.10 новее 0.1.9).
pub fn is_newer(latest: &str, current: &str) -> bool {
    let a = version_parts(latest);
    let b = version_parts(current);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

pub fn current_platform() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else {
        "linux"
    }
}

pub fn select_asset(manifest: &UpdateManifest, platform: &str) -> Option<UpdateAsset> {
    match platform {
        "windows" => manifest.assets.windows_exe.clone(),
        _ => manifest.assets.linux_appimage.clone(),
    }
}

fn check_from_raw(raw: &str, current_version: &str, platform: &str) -> Result<UpdateCheck, CoreError> {
    let manifest: UpdateManifest = serde_json::from_str(raw)
        .map_err(|e| CoreError::new(format!("манифест обновлений: {e}")))?;
    if manifest.version.trim().is_empty() {
        return Err(CoreError::new("манифест обновлений: пустая версия"));
    }
    let asset = select_asset(&manifest, platform);
    Ok(UpdateCheck {
        current_version: current_version.trim().trim_start_matches(['v', 'V']).to_string(),
        available: is_newer(&manifest.version, current_version),
        latest_version: manifest.version.trim().trim_start_matches(['v', 'V']).to_string(),
        notes: manifest.notes,
        pub_date: manifest.pub_date,
        asset,
    })
}

/// Проверка обновлений по манифесту из публичного репозитория релизов.
pub fn check_update(
    current_version: &str,
    platform: &str,
    http: &dyn HttpClient,
) -> Result<UpdateCheck, CoreError> {
    let raw = http.get(MANIFEST_URL)?;
    check_from_raw(&raw, current_version, platform)
}

/// Проверка обновлений с коротким таймаутом (для окна запуска: быстрый выход при отсутствии сети).
pub fn check_update_with_timeout(
    current_version: &str,
    platform: &str,
    timeout: Duration,
) -> Result<UpdateCheck, CoreError> {
    let res = ureq::get(MANIFEST_URL).timeout(timeout).call();
    let raw = match res {
        Ok(resp) => resp
            .into_string()
            .map_err(|e| CoreError::new(format!("http body: {e}")))?,
        Err(ureq::Error::Status(code, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            return Err(CoreError::new(format!(
                "http {code}: {}",
                text.chars().take(200).collect::<String>()
            )));
        }
        Err(e) => return Err(CoreError::new(format!("http: {e}"))),
    };
    check_from_raw(&raw, current_version, platform)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "812GLauncher-update.bin".to_string()
    } else {
        cleaned
    }
}

/// Скачивание файла обновления с прогрессом и проверкой SHA-256.
/// `progress(скачано_байт, всего_байт)`; всего = 0, если сервер не прислал Content-Length.
pub fn download_asset<P: FnMut(u64, u64)>(
    asset: &UpdateAsset,
    dest_dir: &Path,
    mut progress: P,
) -> Result<PathBuf, CoreError> {
    std::fs::create_dir_all(dest_dir).map_err(|e| CoreError::new(format!("папка обновлений: {e}")))?;
    let name = safe_file_name(&asset.name);
    let dest = dest_dir.join(&name);
    let part = dest.with_file_name(format!("{name}.part"));
    let res = ureq::get(&asset.url)
        .timeout(Duration::from_secs(900))
        .call();
    let resp = match res {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => {
            let text = r.into_string().unwrap_or_default();
            return Err(CoreError::new(format!(
                "скачивание обновления: http {code}: {}",
                text.chars().take(200).collect::<String>()
            )));
        }
        Err(e) => return Err(CoreError::new(format!("скачивание обновления: {e}"))),
    };
    let total: u64 = resp
        .header("Content-Length")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(&part)
        .map_err(|e| CoreError::new(format!("файл обновления: {e}")))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut read_total: u64 = 0;
    let mut last_emit: u64 = 0;
    loop {
        let n = reader.read(&mut buf).map_err(|e| CoreError::new(format!("скачивание обновления: {e}")))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| CoreError::new(format!("запись обновления: {e}")))?;
        hasher.update(&buf[..n]);
        read_total += n as u64;
        if read_total - last_emit >= 256 * 1024 || (total > 0 && read_total >= total) {
            progress(read_total, total);
            last_emit = read_total;
        }
    }
    drop(file);
    let got: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let expected = asset.sha256.trim();
    if !expected.is_empty() && !got.eq_ignore_ascii_case(expected) {
        let _ = std::fs::remove_file(&part);
        return Err(CoreError::new("скачанный файл повреждён: SHA-256 не совпадает"));
    }
    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&part, &dest).map_err(|e| CoreError::new(format!("файл обновления: {e}")))?;
    progress(read_total, if total > 0 { total } else { read_total });
    Ok(dest)
}

pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Скрипт для Linux: ждёт выхода лаунчера, подменяет AppImage и запускает новый.
pub fn linux_apply_script(pid: u32, new_file: &Path, target: &Path) -> String {
    format!(
        "#!/bin/sh\n\
while kill -0 {pid} 2>/dev/null; do sleep 0.2; done\n\
new={new}\n\
target={target}\n\
tmp=\"$target.update.$$\"\n\
if cp \"$new\" \"$tmp\" && chmod +x \"$tmp\" && mv -f \"$tmp\" \"$target\"; then\n\
  rm -f \"$new\"\n\
  exec \"$target\" \"$@\"\n\
fi\n\
rm -f \"$tmp\"\n\
chmod +x \"$new\" || exit 1\n\
exec \"$new\" \"$@\"\n",
        pid = pid,
        new = sh_quote(&new_file.to_string_lossy()),
        target = sh_quote(&target.to_string_lossy()),
    )
}

/// Записывает исполняемый скрипт подмены AppImage в папку обновлений.
pub fn write_linux_apply_script(
    dir: &Path,
    pid: u32,
    new_file: &Path,
    target: &Path,
) -> Result<PathBuf, CoreError> {
    std::fs::create_dir_all(dir).map_err(|e| CoreError::new(format!("папка обновлений: {e}")))?;
    let path = dir.join("apply-update.sh");
    std::fs::write(&path, linux_apply_script(pid, new_file, target))
        .map_err(|e| CoreError::new(format!("скрипт обновления: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| CoreError::new(format!("скрипт обновления: {e}")))?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockHttp(String);
    impl HttpClient for MockHttp {
        fn get(&self, _url: &str) -> Result<String, CoreError> {
            Ok(self.0.clone())
        }
    }

    const MANIFEST: &str = r#"{
        "version": "0.1.2",
        "notes": "FPS на Windows и исправления",
        "pub_date": "2026-12-17",
        "assets": {
            "linux_appimage": {"name": "812GLauncher_0.1.2_amd64.AppImage", "url": "https://example/a", "sha256": "aa"},
            "windows_exe": {"name": "812GLauncher_0.1.2_x64-setup.exe", "url": "https://example/w", "sha256": "bb"}
        }
    }"#;

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.1.2", "0.1.1"));
        assert!(is_newer("v0.1.10", "0.1.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.1.1", "0.1.1"));
        assert!(!is_newer("0.1.0", "0.1.1"));
        assert!(!is_newer("0.1.2-beta", "0.1.2"));
    }

    #[test]
    fn check_update_picks_asset_for_platform() {
        let http = MockHttp(MANIFEST.to_string());
        let linux = check_update("0.1.0", "linux", &http).unwrap();
        assert!(linux.available);
        assert_eq!(linux.latest_version, "0.1.2");
        assert_eq!(linux.asset.unwrap().name, "812GLauncher_0.1.2_amd64.AppImage");
        let win = check_update("0.1.0", "windows", &http).unwrap();
        assert_eq!(win.asset.unwrap().name, "812GLauncher_0.1.2_x64-setup.exe");
        let same = check_update("0.1.2", "linux", &http).unwrap();
        assert!(!same.available);
    }

    #[test]
    fn update_handles_missing_platform_asset() {
        let http = MockHttp(r#"{"version":"0.2.0","assets":{"linux_appimage":{"name":"a","url":"u"}}}"#.to_string());
        let win = check_update("0.1.0", "windows", &http).unwrap();
        assert!(win.available);
        assert!(win.asset.is_none());
        assert!(check_update("0.1.0", "linux", &MockHttp("{bad json".into())).is_err());
    }

    #[test]
    fn sanitizes_update_file_name() {
        assert_eq!(safe_file_name("../../evil.exe"), "evil.exe");
        assert_eq!(safe_file_name("C:\\temp\\812 GLauncher.AppImage"), "812_GLauncher.AppImage");
        assert_eq!(safe_file_name(".."), "812GLauncher-update.bin");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn linux_apply_script_waits_and_replaces_appimage() {
        let s = linux_apply_script(1234, Path::new("/tmp/new.ai"), Path::new("/home/u/My Launcher.AppImage"));
        assert!(s.starts_with("#!/bin/sh\n"));
        assert!(s.contains("kill -0 1234"));
        assert!(s.contains("'/tmp/new.ai'"));
        assert!(s.contains("'/home/u/My Launcher.AppImage'"));
        assert!(s.contains("chmod +x"));
        assert!(s.contains("exec \"$target\" \"$@\""));
        assert_eq!(sh_quote("a'b"), "'a'\\''b'");
    }
}
