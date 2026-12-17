//! Плагин Epic Games.
//! Вход: OAuth 2.0 через браузер (auth.rs), без терминала и без ключей.
//! Библиотека: нативные API Epic (launcher assets + catalog titles) по нашему access_token.
//! Установка и запуск: legendary CLI (он использует user.json, который мы пишем после входа)
//! плюс выбранный в настройках Proton (legendary launch --wine).

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::json;

use crate::auth;
use crate::config::Config;
use crate::error::CoreError;
use crate::model::*;
use crate::net::HttpClient;
use crate::providers::Provider;

pub struct EpicProvider {
    http: Arc<dyn HttpClient>,
}

impl EpicProvider {
    pub fn new(http: Arc<dyn HttpClient>) -> Self {
        EpicProvider { http }
    }

    /// Внешний движок загрузки Epic (legendary): путь из конфига, PATH или скачанный лаунчером.
    fn bin(cfg: &Config) -> String {
        match crate::bootstrap::legendary_path(cfg) {
            Some(p) => p.to_string_lossy().to_string(),
            None => "legendary".to_string(),
        }
    }

    /// Установленные игры из installed.json Legendary (если он установлен и что-то ставил).
    fn legendary_installed() -> HashMap<String, (Option<String>, Option<u64>, Option<String>)> {
        let path = auth::legendary_config_dir().join("installed.json");
        let Ok(text) = std::fs::read_to_string(path) else { return HashMap::new() };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return HashMap::new() };
        let mut out = HashMap::new();
        if let Some(map) = v.as_object() {
            for (app, info) in map {
                let install_path = info.get("install_path").and_then(|x| x.as_str()).map(String::from);
                let size = info
                    .get("install_size")
                    .or_else(|| info.get("size_on_disk"))
                    .and_then(|x| x.as_u64());
                let version = info.get("version").and_then(|x| x.as_str()).map(String::from);
                out.insert(app.clone(), (install_path, size, version));
            }
        }
        out
    }
}

/// Действие установки Epic с выбранными пользователем компонентами
/// (пустой список = только обязательные компоненты Fortnite Core).
/// У игр без SDL компоненты игнорируются (legendary получает --skip-sdl).
pub fn epic_install_action(
    cfg: &Config,
    game_id: &str,
    selected: Option<&[String]>,
    languages: Option<&[String]>,
) -> Action {
    let sel: &[String] = selected.unwrap_or(&[]);
    let base = cfg.downloads.install_dir.trim();
    Action::Run {
        program: EpicProvider::bin(cfg),
        args: crate::components::epic_install_args(game_id, sel, languages, if base.is_empty() { None } else { Some(base) }),
    }
}

impl Provider for EpicProvider {
    fn store(&self) -> Store {
        Store::Epic
    }

    fn status(&self, cfg: &Config) -> ProviderStatus {
        if !cfg.epic.authorized() {
            return ProviderStatus::new(Store::Epic, StatusState::NotConfigured, "Вход через Epic не выполнен")
                .with_hint("Нажмите «ВОЙТИ ЧЕРЕЗ EPIC» в настройках");
        }
        let name = cfg.epic.display_name.trim();
        let msg = if name.is_empty() {
            "Аккаунт Epic подключён, купленные игры подтягиваются".to_string()
        } else {
            format!("Вход выполнен: {name}. Купленные игры подтягиваются")
        };
        ProviderStatus::new(Store::Epic, StatusState::Ready, msg)
    }

    fn library(&self, cfg: &Config) -> Result<Vec<Game>, CoreError> {
        if !cfg.epic.authorized() {
            return Ok(Vec::new());
        }
        let token = cfg.epic.access_token.trim();
        if token.is_empty() {
            return Err(CoreError::new("Epic: нет токена доступа, войдите заново"));
        }
        let assets = auth::epic_assets(self.http.as_ref(), token)?;

        // Названия карточек: пакетными запросами (пачки id на namespace) + кэш на диске.
        // Раньше был запрос на каждую игру: библиотека грузилась десятки секунд.
        let mut cache = auth::load_epic_catalog_cache();
        let mut missing: HashMap<String, Vec<String>> = HashMap::new();
        for a in &assets {
            let key = format!("{}|{}", a.namespace, a.catalog_item_id);
            if !cache.contains_key(&key) {
                missing.entry(a.namespace.clone()).or_default().push(a.catalog_item_id.clone());
            }
        }
        let mut cache_changed = false;
        for (ns, ids) in &missing {
            for chunk in ids.chunks(25) {
                match auth::epic_catalog_titles_bulk(self.http.as_ref(), token, ns, chunk) {
                    Ok(map) => {
                        for (id, t) in map {
                            cache.insert(format!("{ns}|{id}"), t);
                        }
                        cache_changed = true;
                    }
                    Err(_) => {
                        // пакетный запрос не прошёл: пробуем по одной, без кэширования ошибок
                        for id in chunk {
                            if let Ok(t) = auth::epic_catalog_title(self.http.as_ref(), token, ns, id) {
                                cache.insert(format!("{ns}|{id}"), t);
                                cache_changed = true;
                            }
                        }
                    }
                }
            }
        }
        if cache_changed {
            auth::save_epic_catalog_cache(&cache);
        }

        let installed = Self::legendary_installed();
        let mut games: Vec<Game> = Vec::new();
        for a in assets {
            let key = format!("{}|{}", a.namespace, a.catalog_item_id);
            let title = match cache.get(&key) {
                Some(Some(t)) => t.clone(),
                Some(None) => continue, // DLC/аддон
                None => continue,       // не удалось узнать название в этот раз
            };
            let mut g = Game::new(Store::Epic, a.app_name.clone(), title);
            g.source = Some(LibrarySource::Account);
            g.extra = json!({ "namespace": a.namespace, "catalog_item_id": a.catalog_item_id });
            if let Some((path, size, ver)) = installed.get(&a.app_name) {
                g.installed = true;
                g.install_path = path.clone();
                g.size_bytes = *size;
                if let Some(v) = ver {
                    g.extra["version"] = json!(v);
                }
            }
            games.push(g);
        }
        games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        Ok(games)
    }

    fn install(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError> {
        // Без выбора компонентов: если у игры есть selective downloads (Fortnite),
        // legendary спрашивал бы в stdin -> EOFError; берём обязательные (--skip-sdl),
        // если SDL нет. С явным выбором см. epic_install_action.
        let base = cfg.downloads.install_dir.trim();
        Ok(Action::Run {
            program: EpicProvider::bin(cfg),
            args: crate::components::epic_install_args(&game.id, &[], None, if base.is_empty() { None } else { Some(base) }),
        })
    }

    fn launch(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError> {
        #[cfg(target_os = "linux")]
        {
            // Выбранный в настройках Proton (из Steam): запускаем игру через wine внутри него.
            if let Some(wine) = crate::proton::resolve_wine(cfg) {
                return Ok(Action::Run {
                    program: EpicProvider::bin(cfg),
                    args: vec![
                        "launch".into(),
                        game.id.clone(),
                        "--wine".into(),
                        wine.to_string_lossy().to_string(),
                    ],
                });
            }
        }
        let _ = cfg;
        Ok(Action::Run { program: EpicProvider::bin(cfg), args: vec!["launch".into(), game.id.clone()] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Мок Epic API: отдаёт assets и catalog по URL.
    struct MockEpic {
        assets: &'static str,
        catalog: &'static str,
    }

    impl HttpClient for MockEpic {
        fn get(&self, _url: &str) -> Result<String, CoreError> {
            Err(CoreError::new("unexpected get"))
        }
        fn get_with_bearer(&self, url: &str, bearer: &str) -> Result<String, CoreError> {
            assert_eq!(bearer, "acc");
            if url.contains("/launcher/api/public/assets/Windows") {
                Ok(self.assets.to_string())
            } else if url.contains("/bulk/items") {
                Ok(self.catalog.to_string())
            } else {
                Err(CoreError::new(format!("unexpected url {url}")))
            }
        }
    }

    fn cfg() -> Config {
        let mut c = Config::default();
        c.epic.access_token = "acc".into();
        c.epic.refresh_token = "ref".into();
        c.epic.account_id = "acc1".into();
        c.epic.display_name = "Player".into();
        c.epic.expires_epoch = auth::now_epoch() + 3600;
        c
    }

    #[test]
    fn status_states() {
        let p = EpicProvider::new(Arc::new(MockEpic { assets: "[]", catalog: "{}" }));
        let c = Config::default();
        assert_eq!(p.status(&c).state, StatusState::NotConfigured);
        let st = p.status(&cfg());
        assert_eq!(st.state, StatusState::Ready);
        assert!(st.message.contains("Player"));
    }

    #[test]
    fn library_uses_assets_and_catalog_titles() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-epic-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        let p = EpicProvider::new(Arc::new(MockEpic {
            assets: r#"[{"appName":"Sugar","namespace":"ns1","catalogItemId":"cid1"},
                        {"appName":"UnrealEngine","namespace":"ue","catalogItemId":"cid2"}]"#,
            catalog: r#"{"cid1":{"title":"Sugar","categories":[{"path":"games"}]}}"#,
        }));
        let games = p.library(&cfg()).unwrap();
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, "Sugar");
        assert_eq!(games[0].title, "Sugar");
        assert_eq!(games[0].store, Store::Epic);
        assert_eq!(games[0].extra["catalog_item_id"], "cid1");
        assert!(!games[0].installed);
    }

    #[test]
    fn install_and_launch_actions_use_legendary() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-epic-actions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        let p = EpicProvider::new(Arc::new(MockEpic { assets: "[]", catalog: "{}" }));
        let c = cfg();
        let g = Game::new(Store::Epic, "Sugar", "Sugar");
        assert_eq!(
            p.install(&c, &g).unwrap(),
            Action::Run {
                program: "legendary".into(),
                args: vec!["install".into(), "--yes".into(), "--skip-sdl".into(), "Sugar".into()]
            }
        );
        assert_eq!(
            p.launch(&c, &g).unwrap(),
            Action::Run { program: "legendary".into(), args: vec!["launch".into(), "Sugar".into()] }
        );
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn launch_uses_selected_proton_wine() {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let home = std::env::temp_dir().join(format!("gl-epic-proton-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &home);
        let tmp = std::env::temp_dir().join(format!("gl-epic-proton-{}", std::process::id()));
        let tool = tmp.join("Proton 9.0");
        std::fs::create_dir_all(tool.join("files/bin")).unwrap();
        std::fs::write(tool.join("proton"), "#!/bin/sh\n").unwrap();
        std::fs::write(tool.join("files/bin/wine64"), "").unwrap();

        let p = EpicProvider::new(Arc::new(MockEpic { assets: "[]", catalog: "{}" }));
        let mut c = Config::default();
        c.proton.tool = tool.join("proton").to_string_lossy().to_string();
        let g = Game::new(Store::Epic, "Sugar", "Sugar");
        match p.launch(&c, &g).unwrap() {
            Action::Run { program, args } => {
                assert_eq!(program, "legendary");
                assert_eq!(args[0], "launch");
                assert_eq!(args[1], "Sugar");
                assert_eq!(args[2], "--wine");
                assert!(args[3].ends_with("files/bin/wine64"));
            }
            other => panic!("ожидался Run, получено {other:?}"),
        }
        c.proton.enabled = false;
        assert_eq!(
            p.launch(&c, &g).unwrap(),
            Action::Run { program: "legendary".into(), args: vec!["launch".into(), "Sugar".into()] }
        );
        let _ = std::fs::remove_dir_all(&tmp);
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&home);
    }
}
