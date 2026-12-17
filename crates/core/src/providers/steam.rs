//! Плагин Steam.
//! Библиотека: Steam Web API IPlayerService/GetOwnedGames (все купленные игры, если профиль открыт)
//! плюс локальный скан libraryfolders.vdf / appmanifest_*.acf (установленные игры).
//! Установка и запуск: официальные URL-схемы steam://install/<appid> и steam://run/<appid>,
//! их выполняет установленный клиент Steam.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::json;

use crate::config::{Config, SteamConfig};
use crate::error::CoreError;
use crate::model::*;
use crate::net::HttpClient;
use crate::providers::Provider;
use crate::vdf::{self, Vdf};

pub struct SteamProvider {
    http: Arc<dyn HttpClient>,
}

impl SteamProvider {
    pub fn new(http: Arc<dyn HttpClient>) -> Self {
        SteamProvider { http }
    }

    /// Если local_roots заданы явно, сканируем только их (удобно для тестов и портативки).
    fn roots(cfg: &SteamConfig) -> Vec<PathBuf> {
        let explicit: Vec<PathBuf> = cfg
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

    fn authorized(cfg: &SteamConfig) -> bool {
        !cfg.steam_id.trim().is_empty()
    }

    /// Список купленных игр Valve отдаёт только по ключу Web API (необязательно).
    fn owned_enabled(cfg: &SteamConfig) -> bool {
        Self::authorized(cfg) && !cfg.api_key.trim().is_empty()
    }

    fn validate_key(cfg: &SteamConfig) -> Result<(), String> {
        let key = cfg.api_key.trim();
        let sid = cfg.steam_id.trim();
        if key.len() != 32 || !key.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("Ключ Steam Web API должен состоять из 32 шестнадцатеричных символов".into());
        }
        if sid.len() != 17 || !sid.chars().all(|c| c.is_ascii_digit()) {
            return Err("SteamID64 должен состоять из 17 цифр".into());
        }
        Ok(())
    }

    fn fetch_owned(&self, cfg: &SteamConfig) -> Result<Vec<Game>, CoreError> {
        let url = format!(
            "https://api.steampowered.com/IPlayerService/GetOwnedGames/v0001/?key={}&steamid={}&include_appinfo=1&include_played_free_games=1&format=json",
            cfg.api_key.trim(),
            cfg.steam_id.trim()
        );
        let body = self.http.get(&url)?;
        let value: serde_json::Value = serde_json::from_str(&body)?;
        let games = value
            .get("response")
            .and_then(|r| r.get("games"))
            .and_then(|g| g.as_array())
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for item in games {
            let appid = match item.get("appid").and_then(|x| x.as_u64()) {
                Some(id) if id > 0 => id,
                _ => continue,
            };
            let raw_title = item.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let title = if raw_title.is_empty() { format!("App {appid}") } else { raw_title };
            if is_tool_or_runtime(appid as u32, &title) {
                continue;
            }
            let mut g = Game::new(Store::Steam, appid.to_string(), title);
            g.source = Some(LibrarySource::Account);
            g.extra = json!({
                "playtime_minutes": item.get("playtime_forever").and_then(|x| x.as_u64()).unwrap_or(0)
            });
            out.push(g);
        }
        Ok(out)
    }
}

impl Provider for SteamProvider {
    fn store(&self) -> Store {
        Store::Steam
    }

    fn status(&self, cfg: &Config) -> ProviderStatus {
        let s = &cfg.steam;
        if !SteamProvider::authorized(s) {
            return ProviderStatus::new(Store::Steam, StatusState::NotConfigured, "Вход через Steam не выполнен")
                .with_hint("Нажмите «ВОЙТИ ЧЕРЕЗ STEAM» в настройках. Установленные игры видны и без входа (локальный скан)");
        }
        let who = {
            let n = s.steam_name.trim();
            if n.is_empty() { String::new() } else { format!(": {n}") }
        };
        let store_cached = crate::steam_store::load_cache().filter(|c| c.steam_id == s.steam_id.trim() && !c.games.is_empty());
        if SteamProvider::owned_enabled(s) {
            if let Err(e) = SteamProvider::validate_key(s) {
                return ProviderStatus::new(Store::Steam, StatusState::Error, e)
                    .with_hint("Исправьте ключ Steam Web API в разделе «Дополнительно» или очистите его");
            }
            ProviderStatus::new(
                Store::Steam,
                StatusState::Ready,
                format!("Вход выполнен{who}. Купленные игры подтягиваются из аккаунта"),
            )
        } else if let Some(c) = &store_cached {
            ProviderStatus::new(
                Store::Steam,
                StatusState::Ready,
                format!("Вход выполнен{who}. Купленные игры подтянуты: {}", c.games.len()),
            )
        } else {
            ProviderStatus::new(
                Store::Steam,
                StatusState::Ready,
                format!("Вход выполнен{who}. Показаны установленные игры (локальный скан)"),
            )
            .with_hint("Нажмите «ПОДТЯНУТЬ БИБЛИОТЕКУ STEAM» в настройках: откроется окно входа Steam, и купленные игры подтянутся без ключей (метод Hydra Launcher)")
        }
    }

    fn library(&self, cfg: &Config) -> Result<Vec<Game>, CoreError> {
        let s = &cfg.steam;
        let roots = SteamProvider::roots(s);
        let local = scan_local(&roots);
        let mut owned = if SteamProvider::owned_enabled(s) {
            if let Err(e) = SteamProvider::validate_key(s) {
                return Err(CoreError::new(e));
            }
            self.fetch_owned(s)?
        } else {
            Vec::new()
        };

        // Купленные игры из веб-сессии магазина (метод Hydra: окно входа -> store RPC).
        if let Some(cache) = crate::steam_store::load_cache() {
            if cache.steam_id == s.steam_id.trim() {
                let have: std::collections::HashSet<String> = owned.iter().map(|g| g.id.clone()).collect();
                for sg in cache.games {
                    let id = sg.appid.to_string();
                    if have.contains(&id) || is_tool_or_runtime(sg.appid, &sg.name) {
                        continue;
                    }
                    let mut g = Game::new(Store::Steam, id, sg.name);
                    g.source = Some(LibrarySource::Account);
                    g.extra = json!({ "playtime_minutes": sg.playtime_minutes });
                    owned.push(g);
                }
            }
        }

        let mut by_id: HashMap<String, Game> = HashMap::new();
        for g in owned {
            by_id.insert(g.id.clone(), g);
        }
        for l in local {
            match by_id.get_mut(&l.id) {
                Some(g) => {
                    g.installed = true;
                    g.install_path = l.install_path;
                    g.size_bytes = l.size_bytes;
                    if let Some(v) = l.extra.get("update_required") {
                        g.extra["update_required"] = v.clone();
                    }
                }
                None => {
                    by_id.insert(l.id.clone(), l);
                }
            }
        }
        // Игровое время: если API его не дал, берём из локального localconfig.vdf Steam.
        let local_pt = local_playtime_minutes(&roots);
        if !local_pt.is_empty() {
            for g in by_id.values_mut() {
                if let Some(mins) = local_pt.get(&g.id) {
                    let has = g.extra.get("playtime_minutes").and_then(|x| x.as_u64()).unwrap_or(0);
                    if has == 0 {
                        g.extra["playtime_minutes"] = json!(mins);
                    }
                }
            }
        }
        let mut games: Vec<Game> = by_id.into_values().collect();
        games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        Ok(games)
    }

    fn install(&self, _cfg: &Config, game: &Game) -> Result<Action, CoreError> {
        Ok(Action::OpenUrl { url: format!("steam://install/{}", game.id) })
    }

    fn launch(&self, _cfg: &Config, game: &Game) -> Result<Action, CoreError> {
        Ok(Action::OpenUrl { url: format!("steam://run/{}", game.id) })
    }
}

/// Известные служебные приложения Steam (не игры): Proton, рантаймы, общие библиотеки.
const TOOL_APPIDS: &[u32] = &[
    228980,  // Steamworks Common Redistributables
    1070560, // Steam Linux Runtime 1.0 (scout)
    1391110, // Steam Linux Runtime 2.0 (soldier)
    1628350, // Steam Linux Runtime 3.0 (sniper)
    4183110, // Steam Linux Runtime 4.0
    1493710, // Proton Experimental
    2180100, // Proton Hotfix
    4628710, // Proton 11.0
    1161040, // Proton BattlEye Runtime
    1826330, // Proton EasyAntiCheat Runtime
    250820,  // SteamVR
];

/// Служебная программа, а не игра: Proton, рантайм, общие библиотеки.
/// В библиотеке лаунчера показываем только игры.
pub fn is_tool_or_runtime(appid: u32, title: &str) -> bool {
    if TOOL_APPIDS.contains(&appid) {
        return true;
    }
    let name = title.to_lowercase();
    const PATTERNS: &[&str] = &[
        "proton",
        "steam linux runtime",
        "steamworks common redistributables",
        "battleye runtime",
        "easyanticheat runtime",
        "steamvr",
        "steam sdk",
        "steam controller",
        "steam audio",
        "dedicated server",
        "redistributable",
    ];
    PATTERNS.iter().any(|p| name.contains(p))
}

/// Корни библиотек Steam: сам root плюс все path из libraryfolders.vdf.
/// Игровое время из локальных данных Steam: userdata/<id>/config/localconfig.vdf,
/// раздел Software/Valve/Steam/apps/<appid>/Playtime. Valve хранит там МИНУТЫ
/// (например 234 = 3 ч 54 мин), поэтому делить на 60 нельзя.
pub fn local_playtime_minutes(roots: &[PathBuf]) -> HashMap<String, u64> {
    let mut out: HashMap<String, u64> = HashMap::new();
    let mut seen: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for root in roots {
        for lib in library_folders(root) {
            let ud = lib.join("userdata");
            let Ok(entries) = std::fs::read_dir(&ud) else { continue };
            for e in entries.flatten() {
                let cfg = e.path().join("config").join("localconfig.vdf");
                if !cfg.is_file() {
                    continue;
                }
                let key = std::fs::canonicalize(&cfg).unwrap_or_else(|_| cfg.clone());
                if !seen.insert(key) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&cfg) else { continue };
                for (appid, mins) in parse_localconfig_playtimes(&text) {
                    let entry = out.entry(appid).or_insert(0);
                    if mins > *entry {
                        *entry = mins;
                    }
                }
            }
        }
    }
    out
}

/// Возвращает (appid, минуты) из localconfig.vdf.
pub fn parse_localconfig_playtimes(text: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let Ok(parsed) = vdf::parse(text) else { return out };
    let Some(apps) = parsed
        .get("UserLocalConfigStore")
        .and_then(|v| v.get("Software"))
        .and_then(|v| v.get("Valve"))
        .and_then(|v| v.get("Steam"))
        .and_then(|v| v.get("apps"))
    else {
        return out;
    };
    for (appid, v) in apps.entries() {
        if let Some(mins) = v.get("Playtime").and_then(|x| x.as_str()).and_then(|s| s.trim().parse::<u64>().ok()) {
            if mins > 0 {
                out.push((appid.clone(), mins));
            }
        }
    }
    out
}

pub fn library_folders(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    push(root.to_path_buf());
    let Some(vdf) = root.join("steamapps").join("libraryfolders.vdf").exists().then(|| std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")).ok()).flatten() else {
        return out;
    };
    let Ok(parsed) = vdf::parse(&vdf) else {
        return out;
    };
    let Some(folders) = parsed.get("libraryfolders") else {
        return out;
    };
    for (_, value) in folders.entries() {
        match value {
            Vdf::Str(s) if !s.trim().is_empty() => push(PathBuf::from(s)),
            Vdf::Map(_) => {
                if let Some(p) = value.get("path").and_then(|x| x.as_str()) {
                    if !p.trim().is_empty() {
                        push(PathBuf::from(p));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Скан установленных игр Steam по appmanifest_*.acf.
pub fn scan_local(roots: &[PathBuf]) -> Vec<Game> {
    let mut out: Vec<Game> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for root in roots {
        if !root.join("steamapps").is_dir() {
            continue;
        }
        for lib in library_folders(root) {
            let apps = lib.join("steamapps");
            let Ok(entries) = std::fs::read_dir(&apps) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(entry.path()) else {
                    continue;
                };
                if let Some(g) = parse_appmanifest(&text, &apps.join("common")) {
                    if seen.insert(g.id.clone()) {
                        out.push(g);
                    }
                }
            }
        }
    }
    out
}

fn parse_appmanifest(text: &str, common_dir: &Path) -> Option<Game> {
    let parsed = vdf::parse(text).ok()?;
    let state = parsed.get("AppState")?;
    let appid = state.get("appid")?.as_str()?.trim().to_string();
    if appid.is_empty() || appid == "0" {
        return None;
    }
    let title = state.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if title.is_empty() {
        return None;
    }
    let installdir = state.get("installdir").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let size = state
        .get("SizeOnDisk")
        .and_then(|v| v.as_str())
        .and_then(|s| s.trim().parse::<u64>().ok());
    if is_tool_or_runtime(appid.parse().unwrap_or(0), &title) {
        return None;
    }
    let mut g = Game::new(Store::Steam, appid, title);
    g.installed = true;
    g.size_bytes = size;
    g.source = Some(LibrarySource::Local);
    if !installdir.is_empty() {
        g.install_path = Some(common_dir.join(installdir).to_string_lossy().to_string());
    }
    // StateFlags Steam: биты 2 (update required), 8 (update queued), 256/512/1024 (обновление идёт/пауза/запущено).
    let flags = state
        .get("StateFlags")
        .and_then(|v| v.as_str())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    if flags & (2 | 8 | 256 | 512 | 1024) != 0 {
        g.extra["update_required"] = json!(true);
    }
    Some(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockHttp {
        body: String,
    }
    impl HttpClient for MockHttp {
        fn get(&self, url: &str) -> Result<String, CoreError> {
            assert!(url.contains("GetOwnedGames"));
            assert!(url.contains("include_appinfo=1"));
            Ok(self.body.clone())
        }
    }

    fn cfg() -> Config {
        let mut c = Config::default();
        c.steam.api_key = "0123456789abcdef0123456789abcdef".into();
        c.steam.steam_id = "76561198000000000".into();
        c
    }

    #[test]
    fn status_depends_on_login_and_optional_key() {
        let p = SteamProvider::new(Arc::new(MockHttp { body: "{}".into() }));
        let mut c = Config::default();
        assert_eq!(p.status(&c).state, StatusState::NotConfigured);
        // вход через Steam (OpenID) без ключа: готово, но только локальные игры
        c.steam.steam_id = "76561198000000000".into();
        c.steam.steam_name = "Player".into();
        let st = p.status(&c);
        assert_eq!(st.state, StatusState::Ready);
        assert!(st.message.contains("Player"));
        assert!(st.message.contains("локальный скан"));
        // с ключом Web API подтягиваются купленные
        c.steam.api_key = "0123456789abcdef0123456789abcdef".into();
        assert!(p.status(&c).message.contains("Купленные"));
        c.steam.api_key = "bad".into();
        assert_eq!(p.status(&c).state, StatusState::Error);
    }

    #[test]
    fn without_key_library_is_local_only() {
        let tmp = std::env::temp_dir().join(format!("gl-steam-localtest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let apps = tmp.join("steamapps");
        std::fs::create_dir_all(apps.join("common/Portal")).unwrap();
        std::fs::write(
            apps.join("appmanifest_400.acf"),
            "\"AppState\"\n{\n \"appid\" \"400\"\n \"name\" \"Portal\"\n \"installdir\" \"Portal\"\n \"SizeOnDisk\" \"7300000000\"\n}\n",
        )
        .unwrap();
        let mut c = Config::default();
        c.steam.local_roots = vec![tmp.to_string_lossy().to_string()];
        // MockHttp паникует, если его вызовут: без ключа сетевых запросов быть не должно
        let p = SteamProvider::new(Arc::new(MockHttp { body: "{}".into() }));
        let games = p.library(&c).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].title, "Portal");
        assert!(games[0].installed);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn tools_are_filtered_out() {
        assert!(is_tool_or_runtime(4628710, "Proton 11.0"));
        assert!(is_tool_or_runtime(0, "Proton BattlEye Runtime"));
        assert!(is_tool_or_runtime(0, "Steam Linux Runtime 3.0 (sniper)"));
        assert!(is_tool_or_runtime(228980, "Steamworks Common Redistributables"));
        assert!(!is_tool_or_runtime(730, "Counter-Strike 2"));
        assert!(!is_tool_or_runtime(3164500, "Schedule I"));
        assert!(!is_tool_or_runtime(400, "Portal"));
    }

    #[test]
    fn parses_owned_games_and_marks_installed_from_local() {
        let tmp = std::env::temp_dir().join(format!("gl-steam-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let apps = tmp.join("steamapps");
        std::fs::create_dir_all(apps.join("common/CS2")).unwrap();
        std::fs::write(
            apps.join("libraryfolders.vdf"),
            format!("\"libraryfolders\"\n{{\n \"0\"\n {{\n  \"path\" \"{}\"\n }}\n}}\n", tmp.display()),
        )
        .unwrap();
        std::fs::write(
            apps.join("appmanifest_730.acf"),
            "\"AppState\"\n{\n \"appid\" \"730\"\n \"name\" \"Counter-Strike 2\"\n \"installdir\" \"CS2\"\n \"SizeOnDisk\" \"35000000000\"\n}\n",
        )
        .unwrap();

        std::fs::write(
            apps.join("appmanifest_731.acf"),
            "\"AppState\"\n{\n \"appid\" \"731\"\n \"name\" \"Proton 11.0\"\n \"installdir\" \"Proton 11.0\"\n \"SizeOnDisk\" \"900000000\"\n}\n",
        )
        .unwrap();

        let body = r#"{"response":{"game_count":3,"games":[{"appid":730,"name":"Counter-Strike 2","playtime_forever":120},{"appid":570,"name":"Dota 2","playtime_forever":5},{"appid":4628710,"name":"Proton 11.0"}]}}"#;
        let mut c = cfg();
        c.steam.local_roots = vec![tmp.to_string_lossy().to_string()];
        let p = SteamProvider::new(Arc::new(MockHttp { body: body.into() }));
        assert_eq!(p.status(&c).state, StatusState::Ready);

        let games = p.library(&c).unwrap();
        assert_eq!(games.len(), 2);
        let cs2 = games.iter().find(|g| g.id == "730").unwrap();
        assert!(cs2.installed);
        assert_eq!(cs2.size_bytes, Some(35_000_000_000));
        assert_eq!(cs2.source, Some(LibrarySource::Account));
        let dota = games.iter().find(|g| g.id == "570").unwrap();
        assert!(!dota.installed);
        assert_eq!(dota.extra["playtime_minutes"], 5);
        assert_eq!(p.install(&c, cs2).unwrap(), Action::OpenUrl { url: "steam://install/730".into() });
        assert_eq!(p.launch(&c, cs2).unwrap(), Action::OpenUrl { url: "steam://run/730".into() });
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
