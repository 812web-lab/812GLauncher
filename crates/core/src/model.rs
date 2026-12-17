use serde::{Deserialize, Serialize};

/// Магазин (провайдер). Список закрыт ядром только для сериализации,
/// добавление нового магазина = новый модуль в providers/.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    Steam,
    Epic,
    Battlenet,
}

impl Store {
    pub fn id(self) -> &'static str {
        match self {
            Store::Steam => "steam",
            Store::Epic => "epic",
            Store::Battlenet => "battlenet",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Store::Steam => "STEAM",
            Store::Epic => "EPIC GAMES",
            Store::Battlenet => "BATTLE.NET",
        }
    }

    pub fn parse(s: &str) -> Option<Store> {
        match s.trim().to_ascii_lowercase().as_str() {
            "steam" => Some(Store::Steam),
            "epic" | "egs" | "epicgames" => Some(Store::Epic),
            "battlenet" | "bnet" | "battle.net" | "blizzard" => Some(Store::Battlenet),
            _ => None,
        }
    }
}

/// Откуда взялась запись в библиотеке.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibrarySource {
    /// Из аккаунта магазина (купленные игры).
    Account,
    /// Найдено локально на диске (установлено).
    Local,
}

/// Одна игра в объединённой библиотеке.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub store: Store,
    /// Идентификатор внутри магазина: Steam appid, Epic app_name, Battle.net uid.
    pub id: String,
    pub title: String,
    pub installed: bool,
    #[serde(default)]
    pub install_path: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub source: Option<LibrarySource>,
    /// Дополнительные данные провайдера (минуты в игре, версия и т.п.).
    #[serde(default)]
    pub extra: serde_json::Value,
}

impl Game {
    pub fn new(store: Store, id: impl Into<String>, title: impl Into<String>) -> Self {
        Game {
            store,
            id: id.into(),
            title: title.into(),
            installed: false,
            install_path: None,
            size_bytes: None,
            source: None,
            extra: serde_json::Value::Null,
        }
    }
}

/// Что нужно сделать оболочке, чтобы установить или запустить игру.
/// Ядро само ничего не запускает: оно только описывает действие.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Открыть URL-схему: steam://install/730, battlenet://WoW и т.п.
    OpenUrl { url: String },
    /// Запустить процесс: legendary install --yes <app_name>.
    Run { program: String, args: Vec<String> },
    /// Автоматически сделать нельзя, показать пользователю инструкцию.
    Manual { instructions: String, url: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusState {
    Ready,
    NotConfigured,
    NeedsAuth,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderStatus {
    pub store: Store,
    pub state: StatusState,
    pub message: String,
    /// Подсказка, что сделать пользователю (для not_configured / needs_auth).
    #[serde(default)]
    pub hint: Option<String>,
}

impl ProviderStatus {
    pub fn new(store: Store, state: StatusState, message: impl Into<String>) -> Self {
        ProviderStatus { store, state, message: message.into(), hint: None }
    }
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// Результат сбора библиотеки со всех включённых магазинов.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryReport {
    pub games: Vec<Game>,
    pub statuses: Vec<ProviderStatus>,
    pub errors: Vec<String>,
}
