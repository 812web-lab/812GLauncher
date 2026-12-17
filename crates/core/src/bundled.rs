//! Встроенные ресурсы «из коробки»: legendary для Epic и MangoHud для FPS-оверлея.
//! Tauri кладёт файлы из `src-tauri/resources` в resource_dir; при старте оболочка
//! раскладывает их в постоянные папки данных, чтобы не зависеть от пути AppImage.

use std::io::Read;
use std::path::{Path, PathBuf};

fn copy_if_changed(src: &Path, dest: &Path, executable: bool) -> Option<PathBuf> {
    if !src.is_file() {
        return None;
    }
    if let Ok(s) = std::fs::read(src) {
        if let Ok(d) = std::fs::read(dest) {
            if s == d {
                #[cfg(unix)]
                if executable {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755));
                }
                return Some(dest.to_path_buf());
            }
        }
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = dest.with_extension(format!("part{}", std::process::id()));
        if std::fs::write(&tmp, &s).is_ok() {
            #[cfg(unix)]
            if executable {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
            }
            if std::fs::rename(&tmp, dest).is_ok() {
                return Some(dest.to_path_buf());
            }
            let _ = std::fs::remove_file(&tmp);
        }
    }
    None
}

/// Имя встроенного бинарника legendary в ресурсах (по платформе).
pub fn bundled_legendary_resource_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "legendary-windows-x64.exe"
    }
    #[cfg(target_arch = "aarch64")]
    {
        "legendary-linux-arm64"
    }
    #[cfg(all(not(target_os = "windows"), not(target_arch = "aarch64")))]
    {
        "legendary-linux-x64"
    }
}

/// Копирует встроенный legendary из ресурсов в `data_dir/bin` (откуда его берёт bootstrap).
pub fn install_bundled_legendary(resource_dir: &Path) -> Option<PathBuf> {
    let src = resource_dir.join("bin").join(bundled_legendary_resource_name());
    let dest = crate::bootstrap::bundled_legendary_path();
    copy_if_changed(&src, &dest, true)
}

/// Путь, куда раскладывается встроенный PresentMon (FPS на Windows).
pub fn presentmon_exe_path() -> PathBuf {
    crate::paths::data_dir().join("bin").join("PresentMon.exe")
}

/// Копирует встроенный PresentMon из ресурсов в `data_dir/bin/PresentMon.exe`.
pub fn install_bundled_presentmon(resource_dir: &Path) -> Option<PathBuf> {
    let src = resource_dir.join("bin").join("PresentMon.exe");
    let dest = presentmon_exe_path();
    copy_if_changed(&src, &dest, true)
}

fn user_implicit_layer_dir() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::paths::home_dir().join(".local/share"));
    base.join("vulkan/implicit_layer.d")
}

fn system_mangohud_manifest_exists(arch: &str) -> bool {
    let file = if arch == "x86_64" { "MangoHud.x86_64.json" } else { "MangoHud.x86.json" };
    ["/usr/share/vulkan/implicit_layer.d", "/etc/vulkan/implicit_layer.d"]
        .iter()
        .any(|d| Path::new(d).join(file).exists())
}

fn write_mangohud_manifest(lib_path: &Path, layer_dir: &Path, arch: &str) -> Option<PathBuf> {
    if !lib_path.is_file() {
        return None;
    }
    let (name, layer) = if arch == "x86_64" {
        ("812GLauncher-MangoHud.x86_64.json", "VK_LAYER_812WEB_MangoHud_x86_64")
    } else {
        ("812GLauncher-MangoHud.x86.json", "VK_LAYER_812WEB_MangoHud_x86")
    };
    let path = layer_dir.join(name);
    let json = format!(
        r#"{{
    "file_format_version": "1.0.0",
    "layer": {{
        "name": "{layer}",
        "type": "GLOBAL",
        "api_version": "1.3.0",
        "library_path": "{}",
        "implementation_version": "1",
        "description": "MangoHud overlay (bundled with 812GLauncher)",
        "functions": {{
            "vkNegotiateLoaderLayerInterfaceVersion": "vkNegotiateLoaderLayerInterfaceVersion"
        }},
        "enable_environment": {{ "MANGOHUD": "1" }},
        "disable_environment": {{ "DISABLE_MANGOHUD": "1" }}
    }}
}}"#,
        lib_path.to_string_lossy().replace('\\', "/")
    );
    let _ = std::fs::create_dir_all(layer_dir);
    std::fs::write(&path, json).ok()?;
    Some(path)
}

/// Распаковывает gzip-ресурс в файл, если содержимое изменилось.
/// Библиотеки MangoHud лежат в ресурсах сжатыми (`.so.gz`), чтобы `linuxdeploy` при сборке
/// AppImage на Ubuntu не пытался проверять ldd у бинарников, собранных на более новом Arch.
fn decompress_gz_if_changed(src: &Path, dest: &Path) -> Option<PathBuf> {
    let compressed = std::fs::read(src).ok()?;
    let mut decoder = flate2::read::GzDecoder::new(&compressed[..]);
    let mut bytes = Vec::new();
    decoder.read_to_end(&mut bytes).ok()?;
    if let Ok(d) = std::fs::read(dest) {
        if d == bytes {
            return Some(dest.to_path_buf());
        }
    }
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = dest.with_extension(format!("part{}", std::process::id()));
    if std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, dest).is_ok() {
        Some(dest.to_path_buf())
    } else {
        let _ = std::fs::remove_file(&tmp);
        None
    }
}

/// Раскладывает встроенные библиотеки MangoHud в `data_dir/mangohud/lib` и, если в системе
/// нет системного MangoHud, добавляет пользовательский Vulkan implicit layer для Arch Linux.
pub fn install_bundled_mangohud(resource_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "linux")]
    {
        let res = resource_dir.join("mangohud");
        let data = crate::overlay::mangohud_dir().join("lib");
        let layer_dir = user_implicit_layer_dir();
        for (arch, sub) in [("x86_64", "x86_64"), ("x86", "x86")] {
            let src = res.join(sub).join("libMangoHud.so.gz");
            let dest = data.join(sub).join("libMangoHud.so");
            if let Some(p) = decompress_gz_if_changed(&src, &dest) {
                out.push(p.clone());
                if !system_mangohud_manifest_exists(arch) {
                    if let Some(m) = write_mangohud_manifest(&p, &layer_dir, arch) {
                        out.push(m);
                    }
                }
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = resource_dir;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_bundled_legendary_and_replaces_older() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("gl-bundled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let res = base.join("res");
        let data = base.join("data");
        std::fs::create_dir_all(res.join("bin")).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(res.join("bin").join(bundled_legendary_resource_name()), b"new-binary").unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &data);
        let dest = install_bundled_legendary(&res).expect("legendary должен установиться");
        std::env::remove_var("812GLAUNCHER_HOME");
        assert_eq!(std::fs::read(&dest).unwrap(), b"new-binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&dest).unwrap().permissions().mode() & 0o111, 0o111);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn installs_bundled_presentmon() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("gl-presentmon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let res = base.join("res");
        let data = base.join("data");
        std::fs::create_dir_all(res.join("bin")).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(res.join("bin").join("PresentMon.exe"), b"MZ-presentmon").unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &data);
        let dest = install_bundled_presentmon(&res).unwrap();
        std::env::remove_var("812GLAUNCHER_HOME");
        assert_eq!(std::fs::read(&dest).unwrap(), b"MZ-presentmon");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn writes_mangohud_manifest_with_absolute_library_path() {
        let base = std::env::temp_dir().join(format!("gl-mh-manifest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let lib = base.join("lib/libMangoHud.so");
        std::fs::create_dir_all(lib.parent().unwrap()).unwrap();
        std::fs::write(&lib, b"x").unwrap();
        let layers = base.join("layers");
        let m = write_mangohud_manifest(&lib, &layers, "x86_64").unwrap();
        let text = std::fs::read_to_string(&m).unwrap();
        assert!(text.contains("VK_LAYER_812WEB_MangoHud_x86_64"));
        assert!(text.contains(&lib.to_string_lossy().replace('\\', "/")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
