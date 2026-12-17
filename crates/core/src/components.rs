//! Дополнительные компоненты установки Epic (selective downloads, SDL).
//! Источник данных — тот же, что использует legendary:
//!   https://api.legendary.gl/v1/sdl/<key>.json  (key: Fortnite, Ginger) —
//! JSON-словарь компонентов: id -> {name, description, tags}. `__required` —
//! обязательные файлы, остальные — дополнительные (Save the World, HD-ассеты,
//! языковые паки озвучки Cyberpunk и т.п.).
//! Свежий ответ API кэшируется в data_dir/sdl-<key>.json; если сети нет,
//! используются встроенные копии данных (на случай офлайна).
//! legendary принимает выбор тегами: `--install-tag <tag>`; пустой тег ""
//! означает «файлы без тегов». Передача `--install-tag` отключает
//! интерактивный опрос SDL в legendary (stdin у нас закрыт).

use serde::{Deserialize, Serialize};

const SDL_API: &str = "https://api.legendary.gl/v1/sdl";

/// Встроенная копия ответа API для Fortnite (на случай отсутствия сети).
const FALLBACK_FORTNITE: &str = r##"{"__required": {"name": "Fortnite Core, Battle Royale, and Save the World", "description": "Common files required to play Fortnite plus the entirety of Battle Royale and Save the World.", "tags": ["CosmeticPreInstall", "DefaultGameplayChunk", "Encrypted", "FNOne", "FatCosmo", "FortniteBR", "FortniteBREpicOnDemand", "FortniteBRHighOnDemand", "FortniteBRSharedIAD_DisableSharedIAD", "FortniteBRSharedIAD_EnableSharedIAD", "FortniteCatchAll", "FrontEnd", "GFP_BRCosmetics", "GFP_BRCosmeticsInstallOnDemand", "GFP_BRCosmeticsInstallOnDemandFat", "GFP_BRRoot", "GFP_BaseInstallRoot", "GFP_BlitzRoot", "GFP_BlitzRootSharedIAD_DisableSharedIAD", "GFP_BlitzRootSharedIAD_EnableSharedIAD", "GFP_CreativeRoot", "GFP_CreativeRootCreativeIAD_DisableCreativeIAD", "GFP_CreativeRootCreativeIAD_EnableCreativeIAD", "GFP_JunoRoot", "GFP_SaveTheWorldRoot", "GFP_Sparks", "Globals", "Langde", "Langes419", "LangesES", "Langfr", "Langit", "Langpl", "Langru", "LangzhCN", "Startup", "UnusedOldEarlyStartupPatcherChunk", ""]}, "high_assets": {"name": "High Quality Assets (Streamed by default)", "description": "High quality textures are streamed on demand by default. To reduce downloads during gameplay, they can optionally be installed.", "tags": ["CosmeticPreInstallOptional", "DefaultGameplayChunkOptional", "EncryptedOptional", "FNOneOptional", "FatCosmoOptional", "FortniteBRHighOptionalInstall", "FortniteBRHighOptionalInstallPlaceholder", "FortniteBROptional", "FortniteCatchAllOptional", "FrontEndOptional", "GFP_BRCosmeticsOptional", "GFP_BRRootOptional", "GFP_BaseInstallRootOptional", "GFP_BlitzRootOptional", "GFP_CreativeRootOptional", "GFP_JunoRootOptional", "GFP_SaveTheWorldRootOptional", "GFP_SparksOptional", "LangdeOptional", "Langes419Optional", "LangesESOptional", "LangfrOptional", "LangitOptional", "LangplOptional", "LangruOptional", "LangzhCNOptional", "StartupOptional"]}, "epic_assets": {"name": "Epic Quality Assets (Streamed by default)", "description": "Epic quality textures are streamed on demand by default. To reduce downloads during gameplay, they can optionally be installed. If the High Quality Assets option is unchecked this will include its data.", "tags": ["CosmeticPreInstallOptional", "DefaultGameplayChunkOptional", "EncryptedOptional", "FNOneOptional", "FatCosmoOptional", "FortniteBRHighOptionalInstall", "FortniteBRHighOptionalInstallPlaceholder", "FortniteBROptional", "FortniteCatchAllOptional", "FrontEndOptional", "GFP_BRCosmeticsOptional", "GFP_BRRootOptional", "GFP_BaseInstallRootOptional", "GFP_BlitzRootOptional", "GFP_CreativeRootOptional", "GFP_JunoRootOptional", "GFP_SaveTheWorldRootOptional", "GFP_SparksOptional", "LangdeOptional", "Langes419Optional", "LangesESOptional", "LangfrOptional", "LangitOptional", "LangplOptional", "LangruOptional", "LangzhCNOptional", "StartupOptional", "FortniteBREpicOptionalInstall"]}}"##;

/// Встроенная копия ответа API для Cyberpunk 2077 (app_name «Ginger»).
const FALLBACK_GINGER: &str = r##"{"cn": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) 中文（中国）", "tags": ["voice_zh_cn"]}, "de": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) Deutsch", "tags": ["voice_de_de"]}, "es": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) español (España)", "tags": ["voice_es_es"]}, "fr": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) français", "tags": ["voice_fr_fr"]}, "it": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) italiano", "tags": ["voice_it_it"]}, "ja": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) 日本語", "tags": ["voice_ja_jp"]}, "ko": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) 한국어", "tags": ["voice_ko_kr"]}, "pl": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) polski", "tags": ["voice_pl_pl"]}, "pt": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) português brasileiro", "tags": ["voice_pt_br"]}, "ru": {"description": "Includes the additional voice over languages available.", "name": "(Language Pack) русский", "tags": ["voice_ru_ru"]}}"##;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Component {
    /// Идентификатор компонента (`__required`, `stw`, `epic_assets`, `lang_ru`...).
    pub id: String,
    /// Человекочитаемое название компонента.
    pub name: String,
    /// Пояснение из SDL-данных (может быть пустым).
    #[serde(default)]
    pub description: String,
    /// Теги файлов legendary, которые нужно скачать для компонента.
    pub tags: Vec<String>,
    /// Обязательный компонент (качается всегда, выключить нельзя).
    pub required: bool,
}

/// Язык озвучки/интерфейса, который в SDL лежит тегами внутри компонентов
/// (Fortnite: Langru, Langde... и их Optional-варианты). Английский — базовые
/// файлы без тега, он есть всегда.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Language {
    pub id: String,
    pub name: String,
    /// Тег файлов языка, например «Langru» (Optional-вариант — «LangruOptional»).
    pub tag: String,
}

/// Всё, что нужно окну установки Epic: компоненты и (если есть) выбор языков.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct EpicOptions {
    pub components: Vec<Component>,
    pub languages: Vec<Language>,
}

/// Языки, доступные для выбора (пока только Fortnite). Английский не в списке:
/// он базовый и присутствует всегда.
pub fn languages_for(key: &str) -> Vec<Language> {
    if key != "Fortnite" {
        return Vec::new();
    }
    let mk = |id: &str, name: &str, tag: &str| Language { id: id.to_string(), name: name.to_string(), tag: tag.to_string() };
    vec![
        mk("de", "Deutsch", "Langde"),
        mk("es419", "Español (Latinoamérica)", "Langes419"),
        mk("esES", "Español (España)", "LangesES"),
        mk("fr", "Français", "Langfr"),
        mk("it", "Italiano", "Langit"),
        mk("pl", "Polski", "Langpl"),
        mk("ru", "Русский", "Langru"),
        mk("cn", "中文（简体）", "LangzhCN"),
    ]
}

/// Ключ SDL для app_name (как get_sdl_appname в legendary: по префиксу).
pub fn sdl_key(app_name: &str) -> Option<&'static str> {
    if app_name.starts_with("Fortnite") {
        Some("Fortnite")
    } else if app_name.starts_with("Ginger") {
        Some("Ginger")
    } else {
        None
    }
}

/// Разбор JSON SDL: словарь id -> {name, description, tags}. Порядок: `__required`
/// первым, остальные — как пришли (после сортировки ключей serde_json:
/// `__required` < `epic_assets` < `high_assets`).
pub fn parse_sdl_json(text: &str) -> Vec<Component> {
    let Ok(map) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(text) else {
        return Vec::new();
    };
    let mut out: Vec<Component> = Vec::new();
    for (id, v) in map {
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(&id).trim().to_string();
        let description = v.get("description").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        let tags: Vec<String> = v
            .get("tags")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|t| t.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();
        if tags.is_empty() {
            continue;
        }
        let required = id == "__required";
        out.push(Component { id, name, description, tags, required });
    }
    out.sort_by_key(|c| !c.required); // обязательные вперёд (стабильная сортировка)
    out
}

fn cache_path(key: &str) -> std::path::PathBuf {
    crate::paths::data_dir().join(format!("sdl-{key}.json"))
}

/// Встроенные данные (офлайн-запас).
pub fn bundled_components(key: &str) -> Vec<Component> {
    match key {
        "Fortnite" => parse_sdl_json(FALLBACK_FORTNITE),
        "Ginger" => parse_sdl_json(FALLBACK_GINGER),
        _ => Vec::new(),
    }
}

/// Компоненты из кэша на диске, иначе встроенные.
pub fn load_components(key: &str) -> Vec<Component> {
    if let Ok(text) = std::fs::read_to_string(cache_path(key)) {
        let parsed = parse_sdl_json(&text);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    bundled_components(key)
}

/// Свежие компоненты из API legendary.gl с сохранением в кэш; при ошибке сети —
/// кэш или встроенные данные.
pub fn refresh_components(http: &dyn crate::net::HttpClient, key: &str) -> Vec<Component> {
    let url = format!("{SDL_API}/{key}.json");
    match http.get(&url) {
        Ok(body) => {
            let parsed = parse_sdl_json(&body);
            if !parsed.is_empty() {
                let p = cache_path(key);
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&p, &body);
                return parsed;
            }
            load_components(key)
        }
        Err(_) => load_components(key),
    }
}

/// Компоненты (SDL) для игры Epic по её app_name (game.id). Пусто, если SDL нет.
pub fn epic_components(app_name: &str) -> Vec<Component> {
    match sdl_key(app_name) {
        Some(key) => load_components(key),
        None => Vec::new(),
    }
}

/// Компоненты + языки из кэша/встроенных данных.
pub fn epic_options(app_name: &str) -> EpicOptions {
    match sdl_key(app_name) {
        Some(key) => EpicOptions { components: load_components(key), languages: languages_for(key) },
        None => EpicOptions::default(),
    }
}

/// Компоненты + языки со свежим запросом к API legendary.gl.
pub fn refresh_options(http: &dyn crate::net::HttpClient, app_name: &str) -> EpicOptions {
    match sdl_key(app_name) {
        Some(key) => EpicOptions { components: refresh_components(http, key), languages: languages_for(key) },
        None => EpicOptions::default(),
    }
}

/// Аргументы `legendary install` с учётом выбранных компонентов и языков.
/// - у игры нет SDL: `install --yes --skip-sdl <id>`;
/// - есть SDL: `install --yes --install-tag "" --install-tag <теги...> <id>`.
///   Обязательные теги берутся всегда, опциональные — только выбранные.
///   `languages`: None = оставить все языки (как в SDL по умолчанию);
///   Some([...]) = оставить только выбранные (английский базовый есть всегда):
///   теги остальных языков (Langde, LangdeOptional, ...) выбрасываются.
///   `base_path`: папка установки (`--base-path <dir>`), пусто/None = ~/Games legendary.
pub fn epic_install_args(
    app_name: &str,
    selected: &[String],
    languages: Option<&[String]>,
    base_path: Option<&str>,
) -> Vec<String> {
    let base = base_path.map(str::trim).filter(|d| !d.is_empty());
    let mut plain = |pre: Vec<String>| -> Vec<String> {
        let mut a = pre;
        if let Some(dir) = base {
            a.push("--base-path".into());
            a.push(dir.to_string());
        }
        a.push(app_name.to_string());
        a
    };
    let Some(key) = sdl_key(app_name) else {
        return plain(vec!["install".into(), "--yes".into(), "--skip-sdl".into()]);
    };
    let comps = load_components(key);
    if comps.is_empty() {
        return plain(vec!["install".into(), "--yes".into(), "--skip-sdl".into()]);
    }
    let langs = languages_for(key);
    let lang_allowed = |tag: &str| -> bool {
        if langs.is_empty() {
            return true;
        }
        for l in &langs {
            let opt = format!("{}Optional", l.tag);
            if tag == l.tag || tag == opt {
                return match languages {
                    None => true,
                    Some(sel) => sel.iter().any(|s| s == &l.id),
                };
            }
        }
        true
    };
    let mut tags: Vec<String> = vec![String::new()]; // "" = файлы без тегов (база, англ.)
    let mut add = |tags: &mut Vec<String>, t: &String| {
        if !tags.contains(t) && lang_allowed(t) {
            tags.push(t.clone());
        }
    };
    for c in &comps {
        if c.required {
            for t in &c.tags {
                add(&mut tags, t);
            }
        }
    }
    for sel in selected {
        if let Some(c) = comps.iter().find(|c| &c.id == sel && !c.required) {
            for t in &c.tags {
                add(&mut tags, t);
            }
        }
    }
    let mut args: Vec<String> = vec!["install".into(), "--yes".into()];
    for t in &tags {
        args.push("--install-tag".into());
        args.push(t.clone());
    }
    if let Some(dir) = base {
        args.push("--base-path".into());
        args.push(dir.to_string());
    }
    args.push(app_name.to_string());
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_home<R>(name: &str, f: impl FnOnce() -> R) -> R {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-comp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        let r = f();
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);
        r
    }

    fn tags_of(args: &[String]) -> Vec<&str> {
        args.windows(2).filter(|w| w[0] == "--install-tag").map(|w| w[1].as_str()).collect()
    }

    #[test]
    fn fortnite_components_from_bundled_data() {
        let c = bundled_components("Fortnite");
        assert_eq!(c.len(), 3);
        assert!(c[0].required);
        assert_eq!(c[0].id, "__required");
        assert!(c[0].name.contains("Fortnite Core"));
        assert!(c[0].tags.iter().any(|t| t == "FortniteBR"));
        assert!(c[0].tags.iter().any(|t| t == "Langru"));
        let ids: Vec<&str> = c.iter().map(|x| x.id.as_str()).collect();
        assert!(ids.contains(&"epic_assets"));
        assert!(ids.contains(&"high_assets"));
        let g = bundled_components("Ginger");
        assert_eq!(g.len(), 10);
        assert!(g.iter().any(|x| x.id == "ru" && x.tags == vec!["voice_ru_ru"]));
        assert!(sdl_key("Fortnite").is_some());
        assert!(sdl_key("Fortnite_Mac").is_some());
        assert!(sdl_key("Ginger").is_some());
        assert!(sdl_key("Sugar").is_none());
    }

    #[test]
    fn languages_for_fortnite_cover_all_sdl_lang_tags() {
        let langs = languages_for("Fortnite");
        assert_eq!(langs.len(), 8);
        let fortnite = bundled_components("Fortnite");
        // каждый Lang*-тег (и его Optional-вариант) из SDL описан в списке языков
        for c in &fortnite {
            for t in &c.tags {
                if t.starts_with("Lang") {
                    let base = t.trim_end_matches("Optional");
                    assert!(langs.iter().any(|l| l.tag == base), "тег {t} не найден среди языков");
                }
            }
        }
        assert!(languages_for("Ginger").is_empty());
    }

    #[test]
    fn parses_sdl_json_and_orders_required_first() {
        let v = parse_sdl_json(r#"{"lang_ru":{"name":"Русский","tags":["chunk8"]},"__required":{"name":"Core","tags":["chunk0",""]}}"#);
        assert_eq!(v[0].id, "__required");
        assert!(v[0].required);
        assert_eq!(v[1].id, "lang_ru");
        assert!(parse_sdl_json("не json").is_empty());
    }

    #[test]
    fn args_without_sdl_game_stay_skip_sdl() {
        with_home("nosdl", || {
            let a = epic_install_args("Sugar", &[], None, None);
            assert_eq!(a, vec!["install", "--yes", "--skip-sdl", "Sugar"]);
        });
    }

    #[test]
    fn args_include_required_and_selected_tags() {
        with_home("args", || {
            let a = epic_install_args("Fortnite", &["epic_assets".into(), "__required".into(), "unknown".into()], None, None);
            let tags = tags_of(&a);
            assert_eq!(tags.first(), Some(&""));
            assert!(tags.contains(&"FortniteBR"));
            assert!(tags.contains(&"Langru"));
            assert!(tags.contains(&"CosmeticPreInstallOptional"));
            assert!(tags.contains(&"FortniteBREpicOptionalInstall"));
            assert_eq!(tags.iter().filter(|t| **t == "").count(), 1, "пустой тег не дублируется");
            assert_eq!(a.last().unwrap(), "Fortnite");
            assert!(!a.contains(&"--skip-sdl".to_string()));

            // только обязательные: без Optional-тегов
            let b = epic_install_args("Fortnite", &[], None, None);
            let tags_b = tags_of(&b);
            assert!(tags_b.contains(&"FortniteBR"));
            assert!(!tags_b.iter().any(|t| t.contains("Optional")));

            // Cyberpunk: обязательных нет, выбран русский язык озвучки
            let c = epic_install_args("Ginger", &["ru".into()], None, None);
            assert_eq!(tags_of(&c), vec!["", "voice_ru_ru"]);
        });
    }

    #[test]
    fn base_path_is_passed_to_legendary() {
        with_home("basepath", || {
            let a = epic_install_args("Fortnite", &[], Some(&["ru".into()]), Some("/mnt/Games812"));
            let i = a.iter().position(|x| x == "--base-path").expect("нет --base-path");
            assert_eq!(a[i + 1], "/mnt/Games812");
            assert_eq!(a.last().unwrap(), "Fortnite");
            assert!(i < a.len() - 2, "--base-path должен идти до имени игры");

            let b = epic_install_args("Sugar", &[], None, Some("/mnt/Games812"));
            assert_eq!(b, vec!["install", "--yes", "--skip-sdl", "--base-path", "/mnt/Games812", "Sugar"]);

            let c = epic_install_args("Sugar", &[], None, Some("   "));
            assert_eq!(c, vec!["install", "--yes", "--skip-sdl", "Sugar"]);
        });
    }

    #[test]
    fn language_filter_keeps_only_chosen_languages() {
        with_home("langs", || {
            // только русский: в обязательных остаётся Langru, остальные Lang* выброшены
            let a = epic_install_args("Fortnite", &["high_assets".into()], Some(&["ru".into()]), None);
            let tags = tags_of(&a);
            assert!(tags.contains(&"Langru"));
            assert!(tags.contains(&"LangruOptional"), "выбранный язык остаётся и в Optional-ассетах");
            assert!(tags.contains(&"FortniteBR"));
            assert!(tags.contains(&"FortniteBRHighOptionalInstall"));
            for bad in ["Langde", "LangdeOptional", "Langfr", "LangzhCN", "Langes419", "Langes419Optional", "Langit", "Langpl", "LangesES"] {
                assert!(!tags.contains(&bad), "тег {bad} должен быть выброшен");
            }
            // English/base: пустой тег на месте
            assert_eq!(tags.first(), Some(&""));

            // два языка
            let b = epic_install_args("Fortnite", &[], Some(&["ru".into(), "de".into()]), None);
            let tb = tags_of(&b);
            assert!(tb.contains(&"Langru") && tb.contains(&"Langde"));
            assert!(!tb.contains(&"Langfr"));

            // пустой выбор = только английский (база)
            let c = epic_install_args("Fortnite", &[], Some(&[]), None);
            let tc = tags_of(&c);
            assert!(!tc.iter().any(|t| t.starts_with("Lang")));
            assert!(tc.contains(&"FortniteBR"));

            // None = все языки (поведение по умолчанию)
            let d = epic_install_args("Fortnite", &[], None, None);
            assert!(tags_of(&d).contains(&"Langde") && tags_of(&d).contains(&"Langru"));
        });
    }
}
