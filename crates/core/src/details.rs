//! Детали игры для карточки: описание, дата выхода, разработчик, издатель, жанры
//! (Steam appdetails) и оценка совместимости ProtonDB (только Steam).
//! Кэш: data_dir/details-cache.json.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::net::HttpClient;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GameDetails {
    pub description: String,
    pub release_date: String,
    pub developers: String,
    pub publishers: String,
    pub genres: String,
    /// "platinum" | "gold" | "silver" | "bronze" | "borked" | "pending" | "" (нет данных).
    pub protondb: String,
}

fn join_strings(v: &serde_json::Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|i| i.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// Разбор ответа Steam appdetails (fields short_description, release_date, developers, publishers, genres).
pub fn parse_steam_details(appid: &str, body: &str) -> GameDetails {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else { return GameDetails::default() };
    let Some(data) = v
        .get(appid)
        .filter(|e| e.get("success").and_then(|s| s.as_bool()) != Some(false))
        .and_then(|e| e.get("data"))
        .filter(|d| !d.is_null())
    else {
        return GameDetails::default();
    };
    let text = |k: &str| {
        data.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let genres = data
        .get("genres")
        .and_then(|g| g.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|i| i.get("description").and_then(|d| d.as_str()))
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    GameDetails {
        description: text("short_description"),
        release_date: data
            .get("release_date")
            .and_then(|r| r.get("date"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        developers: join_strings(data, "developers"),
        publishers: join_strings(data, "publishers"),
        genres,
        protondb: String::new(),
    }
}

/// Разбор ответа ProtonDB summaries: {"tier":"gold",...}.
pub fn parse_protondb(body: &str) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else { return String::new() };
    v.get("tier")
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Детали + ProtonDB для Steam-игры. ProtonDB может не ответить: это не ошибка.
pub fn steam_details(http: &dyn HttpClient, appid: &str, locale: &str) -> Result<GameDetails, CoreError> {
    let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&l={locale}&cc=ru");
    let body = http.get(&url)?;
    let mut d = parse_steam_details(appid, &body);
    let p_url = format!("https://www.protondb.com/api/v1/reports/summaries/{appid}.json");
    if let Ok(pb) = http.get(&p_url) {
        d.protondb = parse_protondb(&pb);
    }
    Ok(d)
}

/* ------------------------------------------------------------------ кэш */

pub fn cache_path() -> std::path::PathBuf {
    crate::paths::data_dir().join("details-cache.json")
}

pub fn load_cache() -> BTreeMap<String, GameDetails> {
    std::fs::read_to_string(cache_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn get_cached(key: &str) -> Option<GameDetails> {
    load_cache().get(key).cloned()
}

pub fn put_cached(key: &str, d: &GameDetails) {
    let mut cache = load_cache();
    cache.insert(key.to_string(), d.clone());
    if let Some(parent) = cache_path().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(&cache) {
        let _ = std::fs::write(cache_path(), text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_details_and_protondb() {
        let body = r#"{"620":{"success":true,"data":{"short_description":"Игра-головоломка","release_date":{"date":"19 апр. 2011"},"developers":["Valve"],"publishers":["Valve"],"genres":[{"id":"1","description":"Экшены"},{"id":"23","description":"Инди"}]}}}"#;
        let d = parse_steam_details("620", body);
        assert_eq!(d.description, "Игра-головоломка");
        assert_eq!(d.release_date, "19 апр. 2011");
        assert_eq!(d.developers, "Valve");
        assert_eq!(d.genres, "Экшены, Инди");
        assert_eq!(parse_protondb(r#"{"tier":"Gold","bestReportedTier":"platinum"}"#), "gold");
        assert!(parse_steam_details("1", r#"{"1":{"success":false}}"#).description.is_empty());
    }
}
