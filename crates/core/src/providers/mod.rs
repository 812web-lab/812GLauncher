//! Контракт плагина-провайдера магазина.
//! Новый магазин = новый модуль в этой папке + строка в registry.rs.
//! Ядро ничего не знает о внутренностях магазинов.

pub mod battlenet;
pub mod epic;
pub mod steam;

use crate::config::Config;
use crate::error::CoreError;
use crate::model::{Action, Game, ProviderStatus, Store};

pub trait Provider: Send + Sync {
    fn store(&self) -> Store;

    /// Текущее состояние магазина для UI: готов / не настроен / нужен вход / ошибка.
    fn status(&self, cfg: &Config) -> ProviderStatus;

    /// Библиотека игр: купленные (если магазин отдаёт список) + установленные локально.
    fn library(&self, cfg: &Config) -> Result<Vec<Game>, CoreError>;

    /// Действие для установки игры. Ядро его не выполняет, а возвращает оболочке.
    fn install(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError>;

    /// Действие для запуска игры.
    fn launch(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError>;
}
