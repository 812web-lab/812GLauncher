//! Вход в магазины: только OAuth/OpenID через браузер, без API-ключей и терминала.
//!
//! Steam: OpenID 2.0 (кнопка «Войти через Steam»). Бэкенд поднимает локальный
//! HTTP-сервер на 127.0.0.1, открывает страницу входа Steam, получает callback,
//! проверяет подпись у Steam и возвращает SteamID64.
//!
//! Epic Games: OAuth 2.0 authorization code (как у Legendary): открываем страницу
//! входа Epic, пользователь копирует код авторизации, бэкенд меняет его на
//! токены (access/refresh), обновляет их сам и пишет сессию в user.json Legendary,
//! чтобы установка/запуск через legendary работали без отдельного входа в терминале.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::EpicConfig;
use crate::error::CoreError;
use crate::net::HttpClient;

/* ====================================================================== кодирование */

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Декодирование base64 (нужно для ответов, которые JS в окне входа присылает в base64).
pub fn base64_decode(input: &str) -> Result<Vec<u8>, CoreError> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    let mut buf: u32 = 0;
    let mut bits = 0u32;
    for b in clean {
        if b == b'=' {
            break;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(CoreError::new("base64: недопустимый символ")),
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// Процентное кодирование для query (unreserved не трогаем).
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn parse_query(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(percent_decode(k), percent_decode(v));
    }
    map
}

pub fn now_epoch() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Unix-время -> ISO 8601 UTC («2026-12-14T23:00:00.000Z») для legendary user.json.
pub fn iso_utc(epoch: i64) -> String {
    let secs = epoch.max(0);
    let days = secs / 86400;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil_from_days (Howard Hinnant)
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if mth <= 2 { y + 1 } else { y };
    format!("{year:04}-{mth:02}-{d:02}T{h:02}:{m:02}:{s:02}.000Z")
}

/* ====================================================================== Steam OpenID */

pub const STEAM_OPENID_ENDPOINT: &str = "https://steamcommunity.com/openid/login";

/// URL страницы входа Steam (OpenID 2.0, «Sign in through Steam»).
pub fn steam_login_url(return_to: &str, realm: &str) -> String {
    let select = "http://specs.openid.net/auth/2.0/identifier_select";
    format!(
        "{STEAM_OPENID_ENDPOINT}?openid.ns={}&openid.mode=checkid_setup&openid.return_to={}&openid.realm={}&openid.identity={}&openid.claimed_id={}",
        percent_encode("http://specs.openid.net/auth/2.0"),
        percent_encode(return_to),
        percent_encode(realm),
        percent_encode(select),
        percent_encode(select),
    )
}

/// `https://steamcommunity.com/openid/id/7656...` -> `7656...`
pub fn steam_id_from_claimed_id(claimed_id: &str) -> Option<String> {
    let id = claimed_id.trim().rsplit('/').next()?.trim();
    if id.len() >= 17 && id.chars().all(|c| c.is_ascii_digit()) {
        Some(id.to_string())
    } else {
        None
    }
}

/// Проверяет OpenID-ответ у Steam (direct verification) и возвращает SteamID64.
pub fn steam_validate(http: &dyn HttpClient, params: &HashMap<String, String>) -> Result<String, CoreError> {
    let mut form: Vec<(String, String)> = params
        .iter()
        .filter(|(k, _)| k.starts_with("openid.") && k.as_str() != "openid.mode")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    form.sort();
    form.push(("openid.mode".to_string(), "check_authentication".to_string()));
    let refs: Vec<(&str, &str)> = form.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let body = http.post_form(STEAM_OPENID_ENDPOINT, &refs, None, None)?;
    if !body.lines().any(|l| l.trim() == "is_valid:true") {
        return Err(CoreError::new("Steam: OpenID-ответ не подтверждён"));
    }
    let claimed = params
        .get("openid.claimed_id")
        .ok_or_else(|| CoreError::new("Steam: в ответе нет openid.claimed_id"))?;
    steam_id_from_claimed_id(claimed).ok_or_else(|| CoreError::new("Steam: не удалось разобрать SteamID64"))
}

/// Вход через Steam целиком: локальный сервер -> браузер -> callback -> проверка -> SteamID64.
/// `open` вызывается с URL страницы входа (оболочка открывает его в браузере).
pub fn steam_login<F: FnOnce(&str)>(http: &dyn HttpClient, open: F, timeout: Duration) -> Result<String, CoreError> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| CoreError::new(format!("не удалось открыть локальный порт для входа: {e}")))?;
    let port = listener.local_addr().map_err(|e| CoreError::new(e.to_string()))?.port();
    listener.set_nonblocking(true).map_err(|e| CoreError::new(e.to_string()))?;

    let return_to = format!("http://127.0.0.1:{port}/steam/callback");
    let realm = format!("http://127.0.0.1:{port}");
    open(&steam_login_url(&return_to, &realm));

    let deadline = Instant::now() + timeout;
    let query = loop {
        if Instant::now() > deadline {
            return Err(CoreError::new("время ожидания входа через Steam истекло"));
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let target = req.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string();
                if let Some(q) = target.strip_prefix("/steam/callback?") {
                    let html = "<!doctype html><html lang=\"ru\"><meta charset=\"utf-8\"><title>812GLauncher</title>\
                        <body style=\"margin:0;background:#0a0f0a;color:#2bad72;font-family:monospace;padding:48px\">\
                        <h1 style=\"letter-spacing:.2em\">ВХОД ВЫПОЛНЕН</h1>\
                        <p>Можно закрыть вкладку и вернуться в 812GLauncher.</p></body></html>";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        html.len(),
                        html
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    break q.to_string();
                }
                let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(80)),
            Err(e) => return Err(CoreError::new(format!("локальный сервер входа: {e}"))),
        }
    };

    let params = parse_query(&query);
    steam_validate(http, &params)
}

/// Ник из публичного профиля Steam (необязательно; при закрытом профиле вернёт None).
pub fn steam_persona(http: &dyn HttpClient, steam_id: &str) -> Option<String> {
    let url = format!("https://steamcommunity.com/profiles/{steam_id}/?xml=1");
    let body = http.get(&url).ok()?;
    let start_tag = "<steamID><![CDATA[";
    let start = body.find(start_tag)? + start_tag.len();
    let end = body[start..].find("]]>")? + start;
    let name = body[start..end].trim().to_string();
    if name.is_empty() || name.contains('<') {
        None
    } else {
        Some(name)
    }
}

/* ====================================================================== Epic Games OAuth */

pub const EPIC_CLIENT_ID: &str = "34a02cf8f4414e29b15921876da36f9a";
pub const EPIC_CLIENT_SECRET: &str = "daafbccc737745039dffe53d94fc76cf";
pub const EPIC_OAUTH_TOKEN: &str = "https://account-public-service-prod03.ol.epicgames.com/account/api/oauth/token";
pub const EPIC_ASSETS: &str = "https://launcher-public-service-prod06.ol.epicgames.com/launcher/api/public/assets/Windows";
pub const EPIC_CATALOG: &str = "https://catalog-public-service-prod06.ol.epicgames.com/catalog/api/shared/namespace";

/// URL входа Epic: после входа Epic покажет код авторизации (authorizationCode).
pub fn epic_login_url() -> String {
    let redirect = format!("https://www.epicgames.com/id/api/redirect?clientId={EPIC_CLIENT_ID}&responseType=code");
    format!("https://www.epicgames.com/id/login?redirectUrl={}", percent_encode(&redirect))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EpicTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub account_id: String,
    pub display_name: String,
    pub expires_epoch: i64,
}

impl EpicTokens {
    pub fn from_token_json(v: &Value) -> Result<EpicTokens, CoreError> {
        if let Some(err) = v.get("errorCode").and_then(|x| x.as_str()) {
            let msg = v.get("errorMessage").and_then(|x| x.as_str()).unwrap_or(err);
            return Err(CoreError::new(format!("Epic: {msg}")));
        }
        let access = v
            .get("access_token")
            .and_then(|x| x.as_str())
            .ok_or_else(|| CoreError::new("Epic: в ответе нет access_token"))?;
        let expires_in = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600) as i64;
        Ok(EpicTokens {
            access_token: access.to_string(),
            refresh_token: v.get("refresh_token").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            account_id: v.get("account_id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            display_name: v.get("displayName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            expires_epoch: now_epoch() + expires_in,
        })
    }
}

fn epic_token_request(http: &dyn HttpClient, form: &[(&str, &str)]) -> Result<EpicTokens, CoreError> {
    let body = http.post_form(EPIC_OAUTH_TOKEN, form, Some((EPIC_CLIENT_ID, EPIC_CLIENT_SECRET)), None)?;
    let v: Value = serde_json::from_str(&body)?;
    EpicTokens::from_token_json(&v)
}

/// Обмен кода авторизации (со страницы Epic) на токены.
pub fn epic_exchange_code(http: &dyn HttpClient, code: &str) -> Result<EpicTokens, CoreError> {
    let code = code.trim();
    if code.is_empty() {
        return Err(CoreError::new("пустой код авторизации Epic"));
    }
    epic_token_request(
        http,
        &[("grant_type", "authorization_code"), ("code", code), ("token_type", "eg1")],
    )
}

/// Обновление access_token по refresh_token.
pub fn epic_refresh(http: &dyn HttpClient, refresh_token: &str) -> Result<EpicTokens, CoreError> {
    epic_token_request(
        http,
        &[("grant_type", "refresh_token"), ("refresh_token", refresh_token), ("token_type", "eg1")],
    )
}

pub fn apply_epic_tokens(cfg: &mut EpicConfig, t: EpicTokens) {
    cfg.access_token = t.access_token;
    if !t.refresh_token.is_empty() {
        cfg.refresh_token = t.refresh_token;
    }
    if !t.account_id.is_empty() {
        cfg.account_id = t.account_id;
    }
    if !t.display_name.is_empty() {
        cfg.display_name = t.display_name;
    }
    cfg.expires_epoch = t.expires_epoch;
}

/// Обновляет access_token, если он истёк (или почти). Возвращает true, если токены изменились.
pub fn epic_refresh_if_needed(http: &dyn HttpClient, cfg: &mut EpicConfig) -> Result<bool, CoreError> {
    if !cfg.authorized() {
        return Ok(false);
    }
    if !cfg.access_token.is_empty() && cfg.expires_epoch > now_epoch() + 60 {
        return Ok(false);
    }
    if cfg.refresh_token.trim().is_empty() {
        return Ok(false);
    }
    let t = epic_refresh(http, &cfg.refresh_token)?;
    apply_epic_tokens(cfg, t);
    Ok(true)
}

/// Каталог legendary: куда положить user.json, чтобы legendary install/launch работали
/// с сессией, полученной нашим OAuth-входом.
pub fn legendary_config_dir() -> PathBuf {
    if let Ok(p) = std::env::var("LEGENDARY_CONFIG_PATH") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    #[cfg(windows)]
    {
        if let Ok(l) = std::env::var("LOCALAPPDATA") {
            if !l.trim().is_empty() {
                return PathBuf::from(l).join("legendary");
            }
        }
    }
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        if !x.trim().is_empty() {
            return PathBuf::from(x).join("legendary");
        }
    }
    crate::paths::home_dir().join(".config").join("legendary")
}

/// Пишет сессию в user.json Legendary (тот же формат, что legendary сохраняет сам).
pub fn write_legendary_session(cfg: &EpicConfig) -> Result<PathBuf, CoreError> {
    let dir = legendary_config_dir();
    std::fs::create_dir_all(&dir)?;
    let expires_at = iso_utc(cfg.expires_epoch);
    let refresh_expires_at = iso_utc(cfg.expires_epoch + 30 * 86400);
    let json = serde_json::json!({
        "access_token": cfg.access_token,
        "expires_in": 3600,
        "expires_at": expires_at,
        "refresh_token": cfg.refresh_token,
        "refresh_expires": 30 * 86400,
        "refresh_expires_at": refresh_expires_at,
        "account_id": cfg.account_id,
        "displayName": cfg.display_name,
        "in_app_id": cfg.account_id,
    });
    let path = dir.join("user.json");
    std::fs::write(&path, serde_json::to_string_pretty(&json)?)?;
    Ok(path)
}

/* ====================================================================== Epic: библиотека */

#[derive(Debug, Clone, PartialEq)]
pub struct EpicAsset {
    pub app_name: String,
    pub namespace: String,
    pub catalog_item_id: String,
}

/// Разбор ответа launcher assets: только приложения (без Unreal Engine).
pub fn parse_epic_assets(assets: &[Value]) -> Vec<EpicAsset> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for a in assets {
        let Some(app_name) = a.get("appName").and_then(|x| x.as_str()) else { continue };
        let Some(ns) = a.get("namespace").and_then(|x| x.as_str()) else { continue };
        let Some(cid) = a.get("catalogItemId").and_then(|x| x.as_str()) else { continue };
        if app_name.is_empty() || ns.is_empty() || cid.is_empty() || ns == "ue" {
            continue;
        }
        if !seen.insert(app_name.to_string()) {
            continue;
        }
        out.push(EpicAsset {
            app_name: app_name.to_string(),
            namespace: ns.to_string(),
            catalog_item_id: cid.to_string(),
        });
    }
    out
}

/// Список доступных приложений аккаунта (Windows, Live).
pub fn epic_assets(http: &dyn HttpClient, access_token: &str) -> Result<Vec<EpicAsset>, CoreError> {
    let body = http.get_with_bearer(&format!("{EPIC_ASSETS}?label=Live"), access_token)?;
    let v: Value = serde_json::from_str(&body)?;
    Ok(parse_epic_assets(v.as_array().map(|a| a.as_slice()).unwrap_or(&[])))
}

/// Заголовок из каталога Epic. None: DLC/аддон или пустая запись.
pub fn parse_catalog_title(catalog_json: &str, catalog_item_id: &str) -> Option<String> {
    let v: Value = serde_json::from_str(catalog_json).ok()?;
    let item = v.get(catalog_item_id).cloned().or_else(|| v.as_object().and_then(|m| m.values().next().cloned()))?;
    if let Some(cats) = item.get("categories").and_then(|c| c.as_array()) {
        if cats.iter().any(|c| c.get("path").and_then(|p| p.as_str()) == Some("addons")) {
            return None;
        }
    }
    item.get("title").and_then(|t| t.as_str()).filter(|t| !t.trim().is_empty()).map(|t| t.to_string())
}

pub fn epic_catalog_title(
    http: &dyn HttpClient,
    access_token: &str,
    namespace: &str,
    catalog_item_id: &str,
) -> Result<Option<String>, CoreError> {
    let url = format!(
        "{EPIC_CATALOG}/{namespace}/bulk/items?id={catalog_item_id}&includeDLCDetails=true&includeMainGameDetails=true&country=US&locale=en-US"
    );
    let body = http.get_with_bearer(&url, access_token)?;
    Ok(parse_catalog_title(&body, catalog_item_id))
}

/// Строгий разбор: берём только объект с ключом, равным id (для пакетных ответов).
pub fn parse_catalog_title_strict(catalog_json: &str, catalog_item_id: &str) -> Option<String> {
    let v: Value = serde_json::from_str(catalog_json).ok()?;
    let item = v.get(catalog_item_id)?;
    if let Some(cats) = item.get("categories").and_then(|c| c.as_array()) {
        if cats.iter().any(|c| c.get("path").and_then(|p| p.as_str()) == Some("addons")) {
            return None;
        }
    }
    item.get("title").and_then(|t| t.as_str()).filter(|t| !t.trim().is_empty()).map(|t| t.to_string())
}

/// Пакетный запрос карточек каталога: один HTTP-запрос на несколько id (быстро вместо запроса на игру).
pub fn epic_catalog_titles_bulk(
    http: &dyn HttpClient,
    access_token: &str,
    namespace: &str,
    ids: &[String],
) -> Result<HashMap<String, Option<String>>, CoreError> {
    let mut out = HashMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    let mut q = format!("id={}", percent_encode(&ids[0]));
    for id in &ids[1..] {
        q.push_str("&id=");
        q.push_str(&percent_encode(id));
    }
    let url = format!(
        "{EPIC_CATALOG}/{namespace}/bulk/items?{q}&includeDLCDetails=true&includeMainGameDetails=true&country=US&locale=en-US"
    );
    let body = http.get_with_bearer(&url, access_token)?;
    for id in ids {
        out.insert(id.clone(), parse_catalog_title_strict(&body, id));
    }
    Ok(out)
}

/* Кэш названий карточек Epic: "namespace|catalogItemId" -> название (или null для DLC/аддона). */

pub fn epic_catalog_cache_path() -> std::path::PathBuf {
    crate::paths::data_dir().join("epic-catalog-cache.json")
}

pub fn load_epic_catalog_cache() -> HashMap<String, Option<String>> {
    std::fs::read_to_string(epic_catalog_cache_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_epic_catalog_cache(cache: &HashMap<String, Option<String>>) {
    if let Some(parent) = epic_catalog_cache_path().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(cache) {
        let _ = std::fs::write(epic_catalog_cache_path(), text);
    }
}

/* ====================================================================== тесты */

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_and_query() {
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(percent_decode("a%20b+c%2F"), "a b c/");
        assert_eq!(percent_encode("a b/c"), "a%20b%2Fc");
        let q = parse_query("openid.mode=id_res&openid.claimed_id=http%3A%2F%2Fsteamcommunity.com%2Fopenid%2Fid%2F76561198000000000");
        assert_eq!(q.get("openid.mode").map(String::as_str), Some("id_res"));
        assert_eq!(
            steam_id_from_claimed_id(q.get("openid.claimed_id").unwrap()).as_deref(),
            Some("76561198000000000")
        );
        assert!(steam_id_from_claimed_id("https://example.com/id/abc").is_none());
    }

    #[test]
    fn iso_time_format() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_utc(1_700_000_000), "2023-11-14T22:13:20.000Z");
    }

    #[test]
    fn steam_login_url_has_openid_params() {
        let u = steam_login_url("http://127.0.0.1:34567/steam/callback", "http://127.0.0.1:34567");
        assert!(u.starts_with(STEAM_OPENID_ENDPOINT));
        assert!(u.contains("openid.mode=checkid_setup"));
        assert!(u.contains("openid.return_to=http%3A%2F%2F127.0.0.1%3A34567%2Fsteam%2Fcallback"));
    }

    #[test]
    fn epic_login_url_points_to_redirect_code() {
        let u = epic_login_url();
        assert!(u.starts_with("https://www.epicgames.com/id/login?redirectUrl="));
        assert!(u.contains("responseType%3Dcode"));
        assert!(u.contains(EPIC_CLIENT_ID));
    }

    #[test]
    fn epic_tokens_from_json() {
        let v: Value = serde_json::from_str(
            r#"{"access_token":"acc","refresh_token":"ref","account_id":"acc1","displayName":"Player","expires_in":7200}"#,
        )
        .unwrap();
        let t = EpicTokens::from_token_json(&v).unwrap();
        assert_eq!(t.access_token, "acc");
        assert_eq!(t.refresh_token, "ref");
        assert_eq!(t.account_id, "acc1");
        assert_eq!(t.display_name, "Player");
        assert!(t.expires_epoch >= now_epoch() + 7000);
        let err: Value = serde_json::from_str(r#"{"errorCode":"errors.com.epicgames.oauth.invalid","errorMessage":"Invalid code"}"#).unwrap();
        assert!(EpicTokens::from_token_json(&err).is_err());
    }

    #[test]
    fn parses_assets_and_catalog() {
        let assets: Vec<Value> = serde_json::from_str(
            r#"[
              {"appName":"Sugar","namespace":"ns1","catalogItemId":"cid1"},
              {"appName":"UnrealEngine","namespace":"ue","catalogItemId":"cid2"},
              {"appName":"Sugar","namespace":"ns1","catalogItemId":"cid1"},
              {"appName":"Celeste","namespace":"ns3","catalogItemId":"cid3"}
            ]"#,
        )
        .unwrap();
        let parsed = parse_epic_assets(&assets);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].app_name, "Sugar");
        assert_eq!(parsed[1].app_name, "Celeste");

        let game = r#"{"cid1":{"title":"Sugar","categories":[{"path":"games"}]}}"#;
        assert_eq!(parse_catalog_title(game, "cid1").as_deref(), Some("Sugar"));
        let dlc = r#"{"cid2":{"title":"Sugar DLC","categories":[{"path":"addons"}]}}"#;
        assert_eq!(parse_catalog_title(dlc, "cid2"), None);
    }
}
