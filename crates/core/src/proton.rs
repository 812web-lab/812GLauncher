//! Поиск Proton-сборок, установленных через Steam (и в compatibilitytools.d).
//! Proton не является магазином, поэтому живёт отдельным модулем, а не плагином-провайдером:
//! его выбирают в настройках, а используют плагины при запуске игр.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::vdf;

/// Одна найденная Proton-сборка.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProtonTool {
    /// Отображаемое имя: "Proton 9.0 (Beta)", "GE-Proton10-4".
    pub name: String,
    /// Папка сборки.
    pub dir: String,
    /// Путь к скрипту `proton`.
    pub script: String,
    /// Wine внутри сборки (нужен для `legendary launch --wine`).
    pub wine: Option<String>,
    /// "steam" (steamapps/common/Proton*) или "custom" (compatibilitytools.d).
    pub source: String,
}

/// Корни Steam: явные local_roots из конфига, иначе автопоиск.
pub fn steam_roots_for(cfg: &Config) -> Vec<PathBuf> {
    let explicit: Vec<PathBuf> = cfg
        .steam
        .local_roots
        .iter()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .collect();
    if !explicit.is_empty() {
        return explicit;
    }
    crate::paths::steam_roots()
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    out.sort();
    out
}

/// Ищет wine внутри сборки Proton: новые (files/bin), старые (dist/bin).
fn find_wine(dir: &Path) -> Option<PathBuf> {
    const CANDIDATES: [&str; 4] = ["files/bin/wine64", "files/bin/wine", "dist/bin/wine64", "dist/bin/wine"];
    CANDIDATES.iter().map(|rel| dir.join(rel)).find(|p| p.is_file())
}

fn proton_script(dir: &Path) -> Option<PathBuf> {
    let p = dir.join("proton");
    p.is_file().then_some(p)
}

/// Имя встроенной сборки Steam: файл version_name, иначе имя папки.
fn steam_tool_name(dir: &Path) -> String {
    if let Ok(text) = std::fs::read_to_string(dir.join("version_name")) {
        let t = text.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// Имя инструмента из compatibilitytools.d: display_name из compatibilitytool.vdf, иначе папка.
fn custom_tool_name(dir: &Path) -> String {
    if let Ok(text) = std::fs::read_to_string(dir.join("compatibilitytool.vdf")) {
        if let Ok(parsed) = vdf::parse(&text) {
            if let Some(tools) = parsed.get("compatibilitytools").and_then(|t| t.get("compat_tools")) {
                for (_, value) in tools.entries() {
                    if let Some(dn) = value.get("display_name").and_then(|x| x.as_str()) {
                        let dn = dn.trim();
                        if !dn.is_empty() {
                            return dn.to_string();
                        }
                    }
                }
            }
        }
    }
    dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// Добавляет сборку в список, дедуплицируя по реальному пути (в Steam много симлинков:
/// ~/.steam/steam, ~/.steam/root указывают в одно место).
fn push_tool(
    tools: &mut Vec<ProtonTool>,
    seen: &mut std::collections::HashSet<String>,
    dir: &Path,
    script: &Path,
    name: String,
    source: &str,
) {
    let canon_dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let canon_script = std::fs::canonicalize(script).unwrap_or_else(|_| script.to_path_buf());
    let key = canon_script.to_string_lossy().to_string();
    if !seen.insert(key) {
        return;
    }
    tools.push(ProtonTool {
        name,
        dir: canon_dir.to_string_lossy().to_string(),
        script: canon_script.to_string_lossy().to_string(),
        wine: find_wine(&canon_dir)
            .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
            .map(|p| p.to_string_lossy().to_string()),
        source: source.into(),
    });
}

/// Возвращает все найденные Proton-сборки: сначала встроенные Steam, затем custom, по алфавиту.
pub fn discover(cfg: &Config) -> Vec<ProtonTool> {
    let mut tools: Vec<ProtonTool> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    for root in steam_roots_for(cfg) {
        // Все библиотеки Steam: сам root плюс пути из libraryfolders.vdf
        // (Proton часто стоит не в основной папке, а во второй библиотеке).
        let mut libs = crate::providers::steam::library_folders(&root);
        if libs.is_empty() {
            libs.push(root.clone());
        }

        for lib in libs {
            // 1. Встроенные Proton из <библиотека>/steamapps/common/Proton*
            let common = lib.join("steamapps").join("common");
            for dir in subdirs(&common) {
                let dir_name = dir.file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                if !dir_name.starts_with("proton") {
                    continue;
                }
                let Some(script) = proton_script(&dir) else {
                    continue;
                };
                push_tool(&mut tools, &mut seen, &dir, &script, steam_tool_name(&dir), "steam");
            }

            // 2. Пользовательские инструменты (GE-Proton и прочие): compatibilitytools.d
            // в корне Steam и в папках библиотек.
            for ct_dir in [
                lib.join("compatibilitytools.d"),
                lib.join("steamapps").join("compatibilitytools.d"),
            ] {
                for dir in subdirs(&ct_dir) {
                    let Some(script) = proton_script(&dir) else {
                        continue;
                    };
                    push_tool(&mut tools, &mut seen, &dir, &script, custom_tool_name(&dir), "custom");
                }
            }
        }
    }

    tools.sort_by(|a, b| {
        let rank = |source: &str| if source == "steam" { 0 } else { 1 };
        rank(&a.source)
            .cmp(&rank(&b.source))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    tools
}

/// Wine выбранного в настройках Proton. None: Proton выключен, не выбран, путь не найден.
pub fn resolve_wine(cfg: &Config) -> Option<PathBuf> {
    if !cfg.proton.enabled {
        return None;
    }
    let sel = cfg.proton.tool.trim();
    if sel.is_empty() {
        return None;
    }
    let path = PathBuf::from(sel);
    let dir = if path.is_dir() { path } else { path.parent()?.to_path_buf() };
    find_wine(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(root: &Path) {
        // Встроенный Proton Steam
        let steam = root.join("steamapps/common/Proton 9.0 (Beta)");
        std::fs::create_dir_all(steam.join("files/bin")).unwrap();
        std::fs::write(steam.join("proton"), "#!/bin/sh\n").unwrap();
        std::fs::write(steam.join("files/bin/wine64"), "").unwrap();
        // Старый Proton с dist/bin и version_name
        let old = root.join("steamapps/common/Proton - Experimental");
        std::fs::create_dir_all(old.join("dist/bin")).unwrap();
        std::fs::write(old.join("proton"), "#!/bin/sh\n").unwrap();
        std::fs::write(old.join("dist/bin/wine"), "").unwrap();
        std::fs::write(old.join("version_name"), "Proton Experimental\n").unwrap();
        // Не Proton: обычная игра
        let game = root.join("steamapps/common/Portal");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("portal.exe"), "").unwrap();
        // Пользовательский GE-Proton
        let ge = root.join("compatibilitytools.d/GE-Proton10-4");
        std::fs::create_dir_all(ge.join("files/bin")).unwrap();
        std::fs::write(ge.join("proton"), "#!/bin/sh\n").unwrap();
        std::fs::write(ge.join("files/bin/wine64"), "").unwrap();
        std::fs::write(
            ge.join("compatibilitytool.vdf"),
            "\"compatibilitytools\"\n{\n \"compat_tools\"\n {\n  \"GE-Proton10-4\"\n  {\n   \"display_name\" \"GE-Proton10-4\"\n  }\n }\n}\n",
        )
        .unwrap();
    }

    #[test]
    fn discovers_steam_and_custom_protons() {
        let tmp = std::env::temp_dir().join(format!("gl-proton-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        fixture(&tmp);

        let mut cfg = Config::default();
        cfg.steam.local_roots = vec![tmp.to_string_lossy().to_string()];
        let tools = discover(&cfg);
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["Proton 9.0 (Beta)", "Proton Experimental", "GE-Proton10-4"]);
        let p9 = &tools[0];
        assert_eq!(p9.source, "steam");
        // пути канонизируются: в фикстуре /tmp может быть симлинком
        let wine9 = PathBuf::from(p9.wine.clone().unwrap());
        assert_eq!(wine9.file_name().unwrap(), "wine64");
        assert!(wine9.starts_with(std::fs::canonicalize(&tmp).unwrap()));
        let exp = &tools[1];
        assert!(exp.wine.as_deref().unwrap().ends_with("dist/bin/wine"));
        let ge = &tools[2];
        assert_eq!(ge.source, "custom");

        // Выбор Proton в конфиге -> resolve_wine возвращает его wine
        cfg.proton.tool = p9.script.clone();
        assert_eq!(resolve_wine(&cfg), Some(PathBuf::from(p9.wine.clone().unwrap())));
        cfg.proton.enabled = false;
        assert_eq!(resolve_wine(&cfg), None);
        cfg.proton.enabled = true;
        cfg.proton.tool = String::new();
        assert_eq!(resolve_wine(&cfg), None);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
