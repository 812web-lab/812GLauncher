use std::path::PathBuf;

/// Папка данных лаунчера: конфиг, кеш библиотеки.
/// Переопределяется переменной 812GLAUNCHER_HOME (удобно для тестов и портативки).
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("812GLAUNCHER_HOME") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    #[cfg(windows)]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            if !a.trim().is_empty() {
                return PathBuf::from(a).join("812GLauncher");
            }
        }
    }
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        if !x.trim().is_empty() {
            return PathBuf::from(x).join("812glauncher");
        }
    }
    home_dir().join(".config").join("812glauncher")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

pub fn cache_path() -> PathBuf {
    data_dir().join("library-cache.json")
}

pub fn home_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(p) = std::env::var("USERPROFILE") {
            if !p.trim().is_empty() {
                return PathBuf::from(p);
            }
        }
    }
    if let Ok(h) = std::env::var("HOME") {
        if !h.trim().is_empty() {
            return PathBuf::from(h);
        }
    }
    PathBuf::from(".")
}

/// Кандидаты корня Steam (папка, внутри которой есть steamapps).
pub fn steam_roots() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Ok(r) = std::env::var("STEAM_ROOT") {
        if !r.trim().is_empty() {
            out.push(PathBuf::from(r));
        }
    }
    let home = home_dir();
    #[cfg(windows)]
    {
        out.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        out.push(PathBuf::from(r"C:\Program Files\Steam"));
    }
    #[cfg(not(windows))]
    {
        out.push(home.join(".local/share/Steam"));
        out.push(home.join(".steam/steam"));
        out.push(home.join(".steam/root"));
        out.push(home.join(".var/app/com.valvesoftware.Steam/data/Steam"));
    }
    out.sort();
    out.dedup();
    out
}

/// Кандидаты расположения Battle.net product.db (Wine, Lutris, Proton, Windows).
pub fn battlenet_product_dbs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let home = home_dir();
    #[cfg(windows)]
    {
        out.push(PathBuf::from(r"C:\ProgramData\Battle.net\Agent\product.db"));
        out.push(PathBuf::from(r"C:\ProgramData\Battle.net\Agent\data\product.db"));
    }
    #[cfg(not(windows))]
    {
        let rel = "drive_c/ProgramData/Battle.net/Agent/product.db";
        out.push(home.join(".wine").join(rel));
        out.push(home.join("Games/battlenet").join(rel));
        out.push(home.join(".local/share/lutris/runners/wine/battlenet").join(rel));
        // Proton: ~/.steam/steam/steamapps/compatdata/<appid>/pfx/drive_c/...
        for base in [home.join(".steam/steam/steamapps/compatdata"), home.join(".local/share/Steam/steamapps/compatdata")] {
            if let Ok(entries) = std::fs::read_dir(&base) {
                for entry in entries.flatten() {
                    let p = entry.path().join("pfx").join(rel);
                    out.push(p);
                }
            }
        }
    }
    out
}
