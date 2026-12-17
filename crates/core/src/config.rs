use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Конфиг лаунчера: включение/отключение плагинов и их настройки.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub steam: SteamConfig,
    pub epic: EpicConfig,
    pub battlenet: BattlenetConfig,
    pub proton: ProtonConfig,
    pub downloads: DownloadsConfig,
    pub ui: UiConfig,
    pub overlay: OverlayConfig,
}

/// Оформление лаунчера.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// Цвет акцента лаунчера («#RRGGBB»): текст, кнопки, линии, сетка. Фон всегда тёмный.
    pub accent: String,
}

/// Внутриигровой оверлей (отдельное прозрачное окно поверх игры, плагин).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayConfig {
    /// Плагин оверлея включён.
    pub enabled: bool,
    /// Показывать оверлей во время игры (переключается горячей клавишей Shift+Num 8).
    pub visible: bool,
    /// Показывать счётчик FPS (источник — лог MangoHud; без него «—»).
    pub fps: bool,
    /// Загрузка процессора, % (среднее по всем ядрам).
    pub cpu: bool,
    /// Общая температура процессора, °C.
    pub cpu_temp: bool,
    /// Оперативная память (использовано / всего).
    pub ram: bool,
    /// Загрузка видеокарты, %.
    pub gpu: bool,
    /// Температура видеокарты, °C.
    pub gpu_temp: bool,
    /// Видеопамять (использовано / всего).
    pub vram: bool,
    /// Угол экрана: top-left | top-right | bottom-left | bottom-right.
    pub position: String,
    /// horizontal | vertical.
    pub orientation: String,
    /// Порядок счётчиков: fps, cpu, ram, gpu, vram.
    pub order: Vec<String>,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        OverlayConfig {
            enabled: true,
            visible: true,
            fps: true,
            cpu: true,
            cpu_temp: true,
            ram: true,
            gpu: true,
            gpu_temp: true,
            vram: true,
            position: "top-left".to_string(),
            orientation: "horizontal".to_string(),
            order: vec![
                "fps".to_string(),
                "cpu".to_string(),
                "cpu_temp".to_string(),
                "ram".to_string(),
                "gpu".to_string(),
                "gpu_temp".to_string(),
                "vram".to_string(),
            ],
        }
    }
}

impl OverlayConfig {
    /// Приводит значения к допустимым (угол, ориентация, порядок счётчиков без дублей).
    pub fn normalized(&self) -> OverlayConfig {
        let mut c = self.clone();
        if !matches!(c.position.as_str(), "top-left" | "top-right" | "bottom-left" | "bottom-right") {
            c.position = "top-left".into();
        }
        if !matches!(c.orientation.as_str(), "horizontal" | "vertical") {
            c.orientation = "horizontal".into();
        }
        let known = ["fps", "cpu", "cpu_temp", "ram", "gpu", "gpu_temp", "vram"];
        let mut out: Vec<String> = Vec::new();
        for k in c.order.iter() {
            if known.contains(&k.as_str()) && !out.contains(k) {
                out.push(k.clone());
            }
        }
        for k in known {
            if !out.iter().any(|x| x == k) {
                out.push(k.to_string());
            }
        }
        c.order = out;
        c
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        UiConfig { accent: "#2BAD72".to_string() }
    }
}

/// Настройки загрузок (общие для всех магазинов).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadsConfig {
    /// Ограничение скорости загрузки, МБ/с. 0 = без ограничения (только Unix).
    pub speed_limit_mbps: f64,
    /// Папка для установки игр Epic (legendary --base-path). Пусто = ~/Games по умолчанию.
    /// Steam спрашивает папку сам, Battle.net качает через свой клиент.
    pub install_dir: String,
}

impl Default for DownloadsConfig {
    fn default() -> Self {
        DownloadsConfig { speed_limit_mbps: 0.0, install_dir: String::new() }
    }
}

/// Proton, выбранный из установленных через Steam сборок.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProtonConfig {
    pub enabled: bool,
    /// Путь к скрипту proton выбранной сборки. Пусто = не выбран.
    pub tool: String,
}

impl Default for ProtonConfig {
    fn default() -> Self {
        ProtonConfig { enabled: true, tool: String::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SteamConfig {
    pub enabled: bool,
    /// SteamID64, полученный входом через Steam (OpenID). Пусто = вход не выполнен.
    pub steam_id: String,
    /// Ник из профиля Steam (для отображения «вошли как»).
    pub steam_name: String,
    /// Необязательный ключ Steam Web API: без него Valve не отдаёт список
    /// купленных игр (только установленные локально). В интерфейсе спрятан.
    pub api_key: String,
    /// Папки Steam для локального скана (корни, где лежит steamapps). Пусто = автопоиск.
    pub local_roots: Vec<String>,
    /// Не открывать окно Steam при запуске Steam-игр: если клиент не запущен,
    /// оболочка поднимает его скрыто (`steam -silent`) и только потом шлёт `steam://run/<appid>`.
    pub launch_silent: bool,
}

impl Default for SteamConfig {
    fn default() -> Self {
        SteamConfig {
            enabled: true,
            steam_id: String::new(),
            steam_name: String::new(),
            api_key: String::new(),
            local_roots: Vec::new(),
            launch_silent: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EpicConfig {
    pub enabled: bool,
    /// Путь к legendary: нужен только для установки и запуска игр (не для входа).
    pub legendary_bin: String,
    /// OAuth-токены Epic, полученные входом через Epic (authorization code flow).
    pub access_token: String,
    pub refresh_token: String,
    pub account_id: String,
    pub display_name: String,
    /// Когда истекает access_token (unix-время, секунды).
    pub expires_epoch: i64,
}

impl Default for EpicConfig {
    fn default() -> Self {
        EpicConfig {
            enabled: true,
            legendary_bin: "legendary".to_string(),
            access_token: String::new(),
            refresh_token: String::new(),
            account_id: String::new(),
            display_name: String::new(),
            expires_epoch: 0,
        }
    }
}

impl EpicConfig {
    /// Вход через Epic выполнен (есть refresh_token или access_token).
    pub fn authorized(&self) -> bool {
        !self.refresh_token.trim().is_empty() || !self.access_token.trim().is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BattlenetConfig {
    pub enabled: bool,
    /// Явный путь к product.db. Пусто = автопоиск (Windows, Wine, Lutris, Proton).
    pub product_db: String,
    /// Аккаунт Battle.net после входа через веб-сессию (ник или пусто).
    #[serde(default)]
    pub account: String,
    /// Закрывать Battle.net после выхода из игры, запущенной через Battle.net (экономит память).
    #[serde(default)]
    pub auto_close_after_game: bool,
    /// Протон-совместимость Battle.net: установка и запуск через выбранный Proton (Linux).
    /// На Windows по умолчанию выключено: Battle.net работает нативно; на Linux включено.
    pub use_proton: bool,
}

impl Default for BattlenetConfig {
    fn default() -> Self {
        BattlenetConfig {
            enabled: true,
            product_db: String::new(),
            account: String::new(),
            auto_close_after_game: false,
            use_proton: !cfg!(windows),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Config, CoreError> {
        if !path.exists() {
            return Ok(Config::default());
        }
        let text = fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }

    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)?;
        fs::write(path, text)?;
        Ok(())
    }

    pub fn enabled(&self, store: crate::model::Store) -> bool {
        use crate::model::Store;
        match store {
            Store::Steam => self.steam.enabled,
            Store::Epic => self.epic.enabled,
            Store::Battlenet => self.battlenet.enabled,
        }
    }
}
