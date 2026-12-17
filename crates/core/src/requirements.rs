//! Системные требования игр (минимальные / рекомендуемые) из магазинов.
//! - Steam: https://store.steampowered.com/api/appdetails?appids=<id>&l=russian
//!   (поле data.pc_requirements.minimum / recommended, HTML);
//! - Epic Games: store-content API по slug
//!   https://store-content.ak.epicgames.com/api/ru-RU/content/products/<slug>
//!   (pages[].data.requirements.systems[] -> details[] {title, minimum, recommended}),
//!   slug строится из названия (проверяется, что ответ 200 и содержит требования);
//! - Battle.net: магазин требований не отдаёт.
//! Ответы кэшируются в data_dir/requirements-cache.json.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::net::HttpClient;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Requirements {
    /// Минимальные требования (многострочный текст).
    pub minimum: String,
    /// Рекомендуемые требования (многострочный текст).
    pub recommended: String,
    /// "steam" | "epic" | "battlenet" (пусто = данных нет).
    pub source: String,
}

impl Requirements {
    pub fn empty(source: &str) -> Self {
        Requirements { minimum: String::new(), recommended: String::new(), source: source.to_string() }
    }
    pub fn has_data(&self) -> bool {
        !self.minimum.trim().is_empty() || !self.recommended.trim().is_empty()
    }
}

/* ------------------------------------------------------------------ HTML -> текст */

fn decode_entities(s: &str) -> String {
    let mut out = s
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    // числовые сущности &#123;
    let mut res = String::with_capacity(out.len());
    let chars: Vec<char> = out.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' && i + 1 < chars.len() && chars[i + 1] == '#' {
            let mut j = i + 2;
            let mut num = String::new();
            while j < chars.len() && chars[j].is_ascii_digit() && num.len() < 7 {
                num.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == ';' && !num.is_empty() {
                if let Ok(code) = num.parse::<u32>() {
                    if let Some(c) = char::from_u32(code) {
                        res.push(c);
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        res.push(chars[i]);
        i += 1;
    }
    out = res;
    out
}

/// HTML требований Steam -> читаемый многострочный текст.
pub fn clean_html(raw: &str) -> String {
    let mut s = raw.to_string();
    // блочные разделители -> перевод строки
    for pat in ["<br>", "<br/>", "<br />", "<BR>", "<BR/>", "</li>", "</p>", "</div>", "</tr>"] {
        s = s.replace(pat, "\n");
    }
    // убрать остальные теги
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let text = decode_entities(&out);
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        // шапки разделов («Минимальные:», «Minimum:») не нужны, они у нас заголовками
        let low = l.to_lowercase();
        if matches!(
            low.trim_end_matches(':'),
            "минимальные" | "минимальные требования" | "minimum" | "minimum requirements" | "рекомендуемые" | "рекомендуемые требования" | "recommended" | "recommended requirements"
        ) {
            continue;
        }
        lines.push(format!("- {}", l));
    }
    lines.join("\n")
}

/* ------------------------------------------------------------------ Steam */

#[derive(Deserialize)]
struct SteamResp {
    success: Option<bool>,
    data: Option<SteamData>,
}

#[derive(Deserialize)]
struct SteamData {
    pc_requirements: Option<serde_json::Value>,
}

/// Разбор ответа Steam appdetails. Пустой Requirements, если данных нет.
pub fn parse_steam_requirements(appid: &str, body: &str) -> Requirements {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else { return Requirements::empty("steam") };
    let Some(entry) = v.get(appid) else { return Requirements::empty("steam") };
    let resp: SteamResp = match serde_json::from_value(entry.clone()) {
        Ok(r) => r,
        Err(_) => return Requirements::empty("steam"),
    };
    if resp.success == Some(false) {
        return Requirements::empty("steam");
    }
    let Some(pr) = resp.data.and_then(|d| d.pc_requirements) else { return Requirements::empty("steam") };
    // У некоторых игр pc_requirements — пустой массив.
    let Some(obj) = pr.as_object() else { return Requirements::empty("steam") };
    let minimum = obj.get("minimum").and_then(|x| x.as_str()).map(clean_html).unwrap_or_default();
    let recommended = obj.get("recommended").and_then(|x| x.as_str()).map(clean_html).unwrap_or_default();
    Requirements { minimum, recommended, source: "steam".into() }
}

pub fn steam_requirements(http: &dyn HttpClient, appid: &str, locale: &str) -> Result<Requirements, CoreError> {
    let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&l={locale}&cc=ru");
    let body = http.get(&url)?;
    Ok(parse_steam_requirements(appid, &body))
}

/* ------------------------------------------------------------------ Epic Games */

/// Slug для store-content API из названия игры: нижний регистр, пробелы и знаки -> дефис.
pub fn epic_slug(title: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for c in title.chars() {
        let c = c.to_lowercase().next().unwrap_or(c);
        if c.is_ascii_alphanumeric() {
            out.push(c);
            prev_dash = false;
        } else if matches!(c, '\'' | '’' | '`') {
            // апострофы просто выкидываем: "Director's" -> "directors"
        } else if (c == ' ' || c == '-' || c == '_' || c == ':' || c == ',' || c == '.' || c == '!' || c == '?' || c == '&') && !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
        // апострофы и прочие знаки просто пропускаем; не-ASCII (кириллица) в slug не попадают
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Извлекает требования Windows из ответа store-content API Epic.
pub fn parse_epic_requirements(body: &str) -> Requirements {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else { return Requirements::empty("epic") };
    let mut systems: Option<Vec<serde_json::Value>> = None;
    if let Some(pages) = v.get("pages").and_then(|p| p.as_array()) {
        for p in pages {
            if let Some(sys) = p
                .get("data")
                .and_then(|d| d.get("requirements"))
                .and_then(|r| r.get("systems"))
                .and_then(|s| s.as_array())
            {
                if systems.is_none() {
                    systems = Some(sys.clone());
                }
            }
        }
    }
    let Some(sys_list) = systems else { return Requirements::empty("epic") };
    // Предпочитаем систему ровно "Windows", иначе первую, начинающуюся с Windows.
    let chosen = sys_list
        .iter()
        .find(|s| s.get("systemType").and_then(|x| x.as_str()) == Some("Windows"))
        .or_else(|| {
            sys_list
                .iter()
                .find(|s| s.get("systemType").and_then(|x| x.as_str()).map(|t| t.to_lowercase().starts_with("windows")).unwrap_or(false))
        });
    let Some(sys) = chosen else { return Requirements::empty("epic") };
    let mut min_lines = Vec::new();
    let mut rec_lines = Vec::new();
    if let Some(details) = sys.get("details").and_then(|d| d.as_array()) {
        for d in details {
            let title = d.get("title").and_then(|x| x.as_str()).unwrap_or("").trim();
            let minimum = d.get("minimum").and_then(|x| x.as_str()).unwrap_or("").trim();
            let recommended = d.get("recommended").and_then(|x| x.as_str()).unwrap_or("").trim();
            let title = match title {
                "OS" => "ОС",
                "Processor" => "Процессор",
                "Memory" => "Оперативная память",
                "Storage" => "Место на диске",
                "Graphics" => "Видеокарта",
                "Network" => "Сеть",
                "Sound Card" => "Звуковая карта",
                other => other,
            };
            if !minimum.is_empty() {
                min_lines.push(format!("- {title}: {minimum}"));
            }
            if !recommended.is_empty() {
                rec_lines.push(format!("- {title}: {recommended}"));
            }
        }
    }
    Requirements { minimum: min_lines.join("\n"), recommended: rec_lines.join("\n"), source: "epic".into() }
}

pub fn epic_requirements(http: &dyn HttpClient, title: &str) -> Result<Requirements, CoreError> {
    let slug = epic_slug(title);
    if slug.is_empty() {
        return Ok(Requirements::empty("epic"));
    }
    let url = format!("https://store-content.ak.epicgames.com/api/ru-RU/content/products/{slug}");
    let body = match http.get(&url) {
        Ok(b) => b,
        Err(_) => return Ok(Requirements::empty("epic")), // 404: другой slug, данных нет
    };
    Ok(parse_epic_requirements(&body))
}

/* ------------------------------------------------------------------ кэш */

pub fn cache_path() -> std::path::PathBuf {
    crate::paths::data_dir().join("requirements-cache.json")
}

pub fn load_cache() -> BTreeMap<String, Requirements> {
    std::fs::read_to_string(cache_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn get_cached(key: &str) -> Option<Requirements> {
    load_cache().get(key).cloned()
}

pub fn put_cached(key: &str, r: &Requirements) {
    let mut cache = load_cache();
    cache.insert(key.to_string(), r.clone());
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
    fn cleans_steam_html() {
        let html = "<strong>Минимальные:</strong><br><ul class=\"bb_ul\"><li><strong>ОС *:</strong> Windows 7<br></li><li><strong>Процессор:</strong> Pentium 4<br></li><li><strong>Память:</strong> 2 GB &amp; больше<br></li></ul>";
        let t = clean_html(html);
        let lines: Vec<&str> = t.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("ОС *: Windows 7"));
        assert!(lines[1].contains("Процессор: Pentium 4"));
        assert!(lines[2].contains("2 GB & больше"));
        assert!(!t.contains("Минимальные"));
        assert!(!t.contains('<'));
    }

    #[test]
    fn parses_steam_appdetails() {
        let body = r#"{"620":{"success":true,"data":{"pc_requirements":{"minimum":"<strong>Минимальные:</strong><br>ОС: Windows 7","recommended":"<strong>Рекомендуемые:</strong><br>ОС: Windows 10"}}}}"#;
        let r = parse_steam_requirements("620", body);
        assert_eq!(r.source, "steam");
        assert_eq!(r.minimum, "- ОС: Windows 7");
        assert_eq!(r.recommended, "- ОС: Windows 10");
        // нет данных
        let r2 = parse_steam_requirements("999", r#"{"999":{"success":false}}"#);
        assert!(!r2.has_data());
        let r3 = parse_steam_requirements("5", r#"{"5":{"success":true,"data":{"pc_requirements":[]}}}"#);
        assert!(!r3.has_data());
    }

    #[test]
    fn builds_epic_slug() {
        assert_eq!(epic_slug("Fortnite"), "fortnite");
        assert_eq!(epic_slug("The Evil Within 2"), "the-evil-within-2");
        assert_eq!(epic_slug("DEATH STRANDING: Director's Cut"), "death-stranding-directors-cut");
    }

    #[test]
    fn parses_epic_requirements() {
        let body = r#"{"pages":[{"data":{"requirements":{"systems":[
            {"systemType":"Windows","details":[
                {"title":"OS","minimum":"Windows 10 64-bit","recommended":"Windows 11 64-bit"},
                {"title":"Processor","minimum":"Core i3","recommended":"Core i7"},
                {"title":"Memory","minimum":"8 GB","recommended":"16 GB"}
            ]},
            {"systemType":"Windows - Epic Quality Presets","details":[]}
        ]}}}]}"#;
        let r = parse_epic_requirements(body);
        assert_eq!(r.source, "epic");
        assert_eq!(r.minimum, "- ОС: Windows 10 64-bit\n- Процессор: Core i3\n- Оперативная память: 8 GB");
        assert_eq!(r.recommended, "- ОС: Windows 11 64-bit\n- Процессор: Core i7\n- Оперативная память: 16 GB");
        assert!(!parse_epic_requirements("{}").has_data());
    }
}
