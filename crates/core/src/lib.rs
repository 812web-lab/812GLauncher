//! 812GLauncher core: ядро лаунчера без UI.
//! Магазины (Steam, Epic Games, Battle.net) подключаются как отдельные плагины-провайдеры.

pub mod auth;
pub mod battlenet_launcher;
pub mod details;
pub mod overlay;
pub mod bootstrap;
pub mod bundled;
pub mod components;
pub mod config;
pub mod error;
pub mod installs;
pub mod model;
pub mod net;
pub mod paths;
pub mod playtime;
pub mod profiles;
pub mod protobuf;
pub mod steam_store;
pub mod proton;
pub mod providers;
pub mod registry;
pub mod requirements;
pub mod sysinfo;
pub mod update;
pub mod vdf;

pub use config::Config;
pub use error::CoreError;
pub use model::{Action, Game, LibraryReport, LibrarySource, ProviderStatus, StatusState, Store};
pub use net::{CommandRunner, HttpClient, SystemCommandRunner, UreqClient};
pub use registry::Launcher;

/// Общий замок для тестов, меняющих переменную окружения 812GLAUNCHER_HOME.
#[doc(hidden)]
pub static TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
