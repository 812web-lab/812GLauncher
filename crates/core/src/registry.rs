//! Реестр плагинов: собирает включённые магазины в единую библиотеку.

use std::sync::Arc;

use crate::config::Config;
use crate::error::CoreError;
use crate::model::*;
use crate::net::HttpClient;
use crate::providers::battlenet::BattlenetProvider;
use crate::providers::epic::EpicProvider;
use crate::providers::steam::SteamProvider;
use crate::providers::Provider;

pub struct Launcher {
    pub config: Config,
    providers: Vec<Box<dyn Provider>>,
}

impl Launcher {
    /// Собирает плагины из конфига. Выключенный плагин не создаётся вообще.
    pub fn new(config: Config, http: Arc<dyn HttpClient>) -> Self {
        let mut providers: Vec<Box<dyn Provider>> = Vec::new();
        if config.steam.enabled {
            providers.push(Box::new(SteamProvider::new(http.clone())));
        }
        if config.epic.enabled {
            providers.push(Box::new(EpicProvider::new(http.clone())));
        }
        if config.battlenet.enabled {
            providers.push(Box::new(BattlenetProvider::new()));
        }
        Launcher { config, providers }
    }

    pub fn stores(&self) -> Vec<Store> {
        self.providers.iter().map(|p| p.store()).collect()
    }

    pub fn statuses(&self) -> Vec<ProviderStatus> {
        self.providers.iter().map(|p| p.status(&self.config)).collect()
    }

    fn provider(&self, store: Store) -> Result<&dyn Provider, CoreError> {
        self.providers
            .iter()
            .find(|p| p.store() == store)
            .map(|p| p.as_ref())
            .ok_or_else(|| CoreError::new(format!("магазин {} отключён или не подключён", store.title())))
    }

    /// Собирает библиотеку всех включённых магазинов.
    /// Ошибка одного магазина не ломает остальные: она попадает в errors.
    pub fn library(&self) -> LibraryReport {
        let mut report = LibraryReport { statuses: self.statuses(), ..Default::default() };
        for p in &self.providers {
            match p.library(&self.config) {
                Ok(mut games) => report.games.append(&mut games),
                Err(e) => report.errors.push(format!("{}: {}", p.store().title(), e)),
            }
        }
        report.games.sort_by(|a, b| {
            b.installed
                .cmp(&a.installed)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        // Самоучёт игрового времени (Epic, Battle.net и всё, что магазин не отдаёт).
        let pt = crate::playtime::load();
        for g in &mut report.games {
            let key = format!("{}:{}", g.store.id(), g.id);
            if let Some(min) = crate::playtime::tracked_minutes(&pt, &key) {
                g.extra["playtime_tracked_minutes"] = serde_json::json!(min);
            }
            if let Some(s) = pt.sessions.get(&key) {
                g.extra["last_played"] = serde_json::json!(s.last_seen);
            }
        }
        report
    }

    /// Находит игру в библиотеке магазина (нужно оболочке при запуске, чтобы начать учёт времени).
    pub fn game(&self, store: Store, id: &str) -> Result<Game, CoreError> {
        let p = self.provider(store)?;
        self.find_game(store, id, p)
    }

    pub fn install(&self, store: Store, id: &str) -> Result<Action, CoreError> {
        let p = self.provider(store)?;
        let game = self.find_game(store, id, p)?;
        p.install(&self.config, &game)
    }

    pub fn launch(&self, store: Store, id: &str) -> Result<Action, CoreError> {
        let p = self.provider(store)?;
        let game = self.find_game(store, id, p)?;
        p.launch(&self.config, &game)
    }

    /// Прямой запуск игры Battle.net без лаунчера Battle.net и без Steam (wine из Proton,
    /// exe игры в её папке). Для остальных магазинов — обычный launch.
    pub fn launch_direct(&self, store: Store, id: &str) -> Result<Action, CoreError> {
        let p = self.provider(store)?;
        let game = self.find_game(store, id, p)?;
        match store {
            Store::Battlenet => crate::battlenet_launcher::launch_direct_action(&self.config, &game),
            _ => p.launch(&self.config, &game),
        }
    }

    fn find_game(&self, store: Store, id: &str, p: &dyn Provider) -> Result<Game, CoreError> {
        let games = p.library(&self.config).map_err(|e| CoreError::new(format!("{}: {}", store.title(), e)))?;
        games
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| CoreError::new(format!("игра {id} не найдена в библиотеке {}", store.title())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoHttp;
    impl HttpClient for NoHttp {
        fn get(&self, _url: &str) -> Result<String, CoreError> {
            Err(CoreError::new("offline"))
        }
    }
    #[test]
    fn disabled_plugin_is_not_created() {
        let mut cfg = Config::default();
        cfg.steam.enabled = false;
        cfg.epic.enabled = false;
        cfg.battlenet.enabled = true;
        let l = Launcher::new(cfg, Arc::new(NoHttp));
        assert_eq!(l.stores(), vec![Store::Battlenet]);
        let rep = l.library();
        assert_eq!(rep.statuses.len(), 1);
        assert!(l.install(Store::Steam, "730").is_err());
    }
}
