//! Купленные игры Steam через веб-сессию магазина (метод Hydra Launcher).
//!
//! Hydra не хранит ключ Steam Web API: окно входа открывается прямо в приложении,
//! после входа (cookie магазина store.steampowered.com) список купленных игр берётся
//! внутренним вызовом магазина:
//!   GET https://store.steampowered.com/um/Player/GetOwnedGames/?input_protobuf_encoded=<base64>
//! (protobuf: запрос {steamid fixed64=1, include_appinfo=2, include_played_free_games=3},
//!  ответ {game_count=1, games=[{appid=1, name=2, playtime_forever=4(min), ...}]}).
//! Здесь: сборка запроса, разбор ответа и кэш на диске.

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::protobuf::{self, PbValue};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StoreGame {
    pub appid: u32,
    pub name: String,
    /// Время в игре в минутах (playtime_forever в этом API уже в минутах).
    #[serde(default)]
    pub playtime_minutes: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StoreCache {
    pub steam_id: String,
    #[serde(default)]
    pub games: Vec<StoreGame>,
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

/// Protobuf-запрос Player/GetOwnedGames:
/// steamid=1 (uint64, varint!), include_appinfo=2 (bool), include_played_free_games=3 (bool).
/// ВАЖНО: steamid — varint (тег 0x08), а не fixed64; с fixed64 магазин отдаёт пустой ответ.
pub fn encode_request(steam_id: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    out.push(0x08); // поле 1, wire type 0 (varint)
    put_varint(&mut out, steam_id);
    out.push(0x10); // поле 2, varint
    out.push(0x01);
    out.push(0x18); // поле 3, varint
    out.push(0x01);
    out
}

/// URL вызова магазина для окна входа (JS в окне делает fetch с cookie).
pub fn request_url(steam_id: u64) -> String {
    let enc = crate::auth::percent_encode(&crate::auth::base64_encode(&encode_request(steam_id)));
    format!("https://store.steampowered.com/um/Player/GetOwnedGames/?input_protobuf_encoded={enc}")
}

/// Разбор protobuf-ответа OwnedGames.
pub fn parse_owned_games(data: &[u8]) -> Result<Vec<StoreGame>, CoreError> {
    let top = protobuf::fields(data)?;
    let mut out = Vec::new();
    for (num, val) in &top {
        if *num == 2 {
            if let PbValue::Bytes(msg) = val {
                let f = protobuf::fields(msg)?;
                let appid = protobuf::varint_field(&f, 1).unwrap_or(0) as u32;
                let name = protobuf::str_field(&f, 2).unwrap_or("").trim().to_string();
                let playtime = protobuf::varint_field(&f, 4).unwrap_or(0) as u32;
                if appid > 0 && !name.is_empty() {
                    out.push(StoreGame { appid, name, playtime_minutes: playtime });
                }
            }
        }
    }
    Ok(out)
}

/// Cookie-файл WebKit (Netscape-формат): строки через табуляцию,
/// `#HttpOnly_домен  FALSE  /  TRUE  срок  имя  значение  SameSite`.
/// Возвращает значение Cookie-заголовка для host (только подходящие по домену cookie).
pub fn cookie_header_from_netscape(text: &str, host: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for line in text.lines() {
        let mut line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with("# ") || line == "#" {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#HttpOnly_") {
            line = rest;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 {
            continue;
        }
        let domain = f[0].trim_start_matches('.');
        let (name, value) = (f[5], f[6]);
        if name.is_empty() {
            continue;
        }
        let matches = host.eq_ignore_ascii_case(domain) || host.to_ascii_lowercase().ends_with(&format!(".{}", domain.to_ascii_lowercase()));
        if matches && seen.insert(name.to_string()) {
            parts.push(format!("{name}={value}"));
        }
    }
    parts.join("; ")
}

/// Есть ли в Cookie-заголовке сессия Steam (steamLoginSecure).
pub fn has_steam_session(cookie_header: &str) -> bool {
    cookie_header
        .split(';')
        .any(|p| p.trim().starts_with("steamLoginSecure=") && p.trim().len() > "steamLoginSecure=".len())
}

/// Купленные игры Steam через сессию магазина (cookie из окна входа).
pub fn fetch_owned_games(
    http: &dyn crate::net::HttpClient,
    steam_id: u64,
    cookie_header: &str,
) -> Result<Vec<StoreGame>, CoreError> {
    let body = http.get_bytes_with_cookie(&request_url(steam_id), cookie_header)?;
    parse_owned_games(&body)
}

pub fn cache_path() -> std::path::PathBuf {
    crate::paths::data_dir().join("steam-store-owned.json")
}

pub fn load_cache() -> Option<StoreCache> {
    let text = std::fs::read_to_string(cache_path()).ok()?;
    let c: StoreCache = serde_json::from_str(&text).ok()?;
    (!c.games.is_empty()).then_some(c)
}

pub fn save_cache(steam_id: &str, games: &[StoreGame]) -> Result<(), CoreError> {
    let p = cache_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let c = StoreCache { steam_id: steam_id.to_string(), games: games.to_vec() };
    std::fs::write(p, serde_json::to_string_pretty(&c)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_matches_steam_schema() {
        // steamid — ВАРИНТ в поле 1 (0x08), затем флаги 0x10 0x01, 0x18 0x01.
        let b = encode_request(400);
        assert_eq!(b[0], 0x08);
        assert_eq!(b[1], 0x90); // 400 = 0b110010000 → varint 0x90 0x03
        assert_eq!(b[2], 0x03);
        assert_eq!(&b[3..], &[0x10, 0x01, 0x18, 0x01]);
        // большое steamid (64-бит) кодируется варинтом без потерь
        let big = encode_request(76561198407915053);
        let mut v: u64 = 0;
        let mut shift = 0;
        for &x in &big[1..] {
            v |= ((x & 0x7f) as u64) << shift;
            if x & 0x80 == 0 {
                break;
            }
            shift += 7;
        }
        assert_eq!(v >> 7 << 7 | (v & 0x7f), 76561198407915053);
    }

    #[test]
    fn parses_netscape_cookie_jar() {
        let jar = "#HttpOnly_.steampowered.com\tTRUE\t/\tFALSE\t0\tak_bmsc\tabc\tLax\n\
                   #HttpOnly_store.steampowered.com\tFALSE\t/\tTRUE\t0\tsteamLoginSecure\t7656%7C%7Ctok\tNone\n\
                   login.steampowered.com\tFALSE\t/\tTRUE\t0\tsteamRefresh_steam\t7656%7C%7Cref\tNone\n\
                   example.com\tFALSE\t/\tFALSE\t0\tother\txxx\tNone\n";
        let h = cookie_header_from_netscape(jar, "store.steampowered.com");
        assert!(h.contains("steamLoginSecure=7656%7C%7Ctok"));
        assert!(h.contains("ak_bmsc=abc"));
        assert!(!h.contains("steamRefresh_steam=")); // login.steampowered.com не входит в домен store.steampowered.com
        assert!(!h.contains("other=xxx"));
        assert!(has_steam_session(&h));
        // cookie для login.steampowered.com отдаются только своему хосту
        let hl = cookie_header_from_netscape(jar, "login.steampowered.com");
        assert!(hl.contains("steamRefresh_steam="));
        assert!(!has_steam_session(&hl));
        // другой хост не получает steamLoginSecure
        let h2 = cookie_header_from_netscape(jar, "example.com");
        assert!(!has_steam_session(&h2));
    }

    /// Собираем минимальный ответ OwnedGames руками и проверяем разбор.
    #[test]
    fn parses_owned_games_response() {
        fn varint(mut v: u64) -> Vec<u8> {
            let mut o = Vec::new();
            loop {
                let mut b = (v & 0x7f) as u8;
                v >>= 7;
                if v != 0 {
                    b |= 0x80;
                }
                o.push(b);
                if v == 0 {
                    return o;
                }
            }
        }
        fn field(num: u32, wire: u32, data: &[u8]) -> Vec<u8> {
            let mut o = varint(((num << 3) | wire) as u64);
            o.extend_from_slice(data);
            o
        }
        fn game(appid: u64, name: &str, minutes: u64) -> Vec<u8> {
            let mut g = Vec::new();
            g.extend(field(1, 0, &varint(appid)));
            g.extend(field(2, 2, &[varint(name.len() as u64), name.as_bytes().to_vec()].concat()));
            g.extend(field(4, 0, &varint(minutes)));
            g
        }
        let mut resp = Vec::new();
        resp.extend(field(1, 0, &varint(2))); // game_count
        let g1 = game(400, "Portal", 125);
        resp.extend(field(2, 2, &[varint(g1.len() as u64), g1].concat()));
        let g2 = game(730, "Counter-Strike 2", 0);
        resp.extend(field(2, 2, &[varint(g2.len() as u64), g2].concat()));

        let games = parse_owned_games(&resp).unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0], StoreGame { appid: 400, name: "Portal".into(), playtime_minutes: 125 });
        assert_eq!(games[1].appid, 730);
        assert_eq!(games[1].name, "Counter-Strike 2");
    }

    #[test]
    fn empty_body_is_empty_list() {
        assert!(parse_owned_games(&[]).unwrap().is_empty());
    }
}
