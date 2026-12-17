//! Плагин Battle.net.
//! Публичного API у Blizzard нет: список купленных игр аккаунта получить нельзя
//! (OAuth Blizzard отдаёт данные игр, но не лицензии). Поэтому плагин читает
//! локальную библиотеку из product.db (protobuf, тот же формат, что у Lutris)
//! и умеет открывать страницу игры в клиенте Battle.net через battlenet://.
//! Установка выполняется только самим клиентом Battle.net.

use std::path::PathBuf;

use serde_json::json;

use crate::config::Config;
use crate::error::CoreError;
use crate::model::*;
use crate::protobuf::{self, PbValue};
use crate::providers::Provider;

pub struct BattlenetProvider;

impl BattlenetProvider {
    pub fn new() -> Self {
        BattlenetProvider
    }

    /// Путь к product.db: из конфига, иначе наш собственный префикс Battle.net
    /// (<база установок>/Battle.net/pfx/...), иначе автопоиск по типовым местам.
    pub fn db_path(cfg: &Config) -> Option<PathBuf> {
        let explicit = cfg.battlenet.product_db.trim();
        if !explicit.is_empty() {
            let p = PathBuf::from(explicit);
            return p.exists().then_some(p);
        }
        let own = crate::battlenet_launcher::prefix_dir(cfg)
            .join("drive_c/ProgramData/Battle.net/Agent/product.db");
        if own.exists() {
            return Some(own);
        }
        crate::paths::battlenet_product_dbs().into_iter().find(|p| p.exists())
    }
}

impl Default for BattlenetProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl Provider for BattlenetProvider {
    fn store(&self) -> Store {
        Store::Battlenet
    }

    fn status(&self, cfg: &Config) -> ProviderStatus {
        let explicit = cfg.battlenet.product_db.trim();
        let web = load_web_cache().filter(|c| !c.games.is_empty());
        if let Some(w) = &web {
            let who = {
                let cfg_acc = cfg.battlenet.account.trim();
                let a = if cfg_acc.is_empty() { w.account.trim() } else { cfg_acc };
                if a.is_empty() { String::new() } else { format!(": {a}") }
            };
            let mut msg = format!("Аккаунт Battle.net подключён{who}. Игр в аккаунте: {}", w.games.len());
            if let Some(note) = subscription_note(&w.subscriptions) {
                msg.push_str(". Подписка: ");
                msg.push_str(&note);
            }
            return ProviderStatus::new(Store::Battlenet, StatusState::Ready, msg)
                .with_hint("Установка и запуск идут через клиент Battle.net (battlenet://): прямой загрузчик требует протокола Blizzard TACT/NGDP. WoW: Forever и WoW Classic работают по подписке WoW");
        }
        match BattlenetProvider::db_path(cfg) {
            Some(p) => ProviderStatus::new(
                Store::Battlenet,
                StatusState::Ready,
                format!("Локальная библиотека Battle.net ({})", p.display()),
            ),
            None if !explicit.is_empty() => ProviderStatus::new(
                Store::Battlenet,
                StatusState::Error,
                format!("Файл product.db не найден: {explicit}"),
            )
            .with_hint("Проверьте путь в настройках"),
            None => ProviderStatus::new(
                Store::Battlenet,
                StatusState::NotConfigured,
                "Клиент Battle.net не найден на этом компьютере",
            )
            .with_hint("Установите клиент Battle.net или укажите путь к product.db. Список купленных игр Blizzard не отдаёт: публичного API нет"),
        }
    }

    fn library(&self, cfg: &Config) -> Result<Vec<Game>, CoreError> {
        let mut games: Vec<Game> = Vec::new();
        let mut installed_codes: std::collections::HashSet<String> = std::collections::HashSet::new();
        if let Some(path) = BattlenetProvider::db_path(cfg) {
            let data = std::fs::read(&path)?;
            for g in parse_product_db(&data)? {
                installed_codes.insert(product_code(&g).to_lowercase());
                games.push(g);
            }
        }
        // Купленные игры из веб-сессии аккаунта Battle.net (account.battle.net/api/games-and-subs).
        if let Some(web) = load_web_cache() {
            for wg in web.games {
                if installed_codes.contains(&wg.code.to_lowercase()) {
                    continue;
                }
                let mut g = Game::new(Store::Battlenet, wg.code.clone(), wg.title.clone());
                g.source = Some(LibrarySource::Account);
                g.extra = json!({ "product_code": wg.code });
                games.push(g);
            }
        }
        games.sort_by(|a, b| {
            b.installed
                .cmp(&a.installed)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        Ok(games)
    }

    /// Установка/обновление Battle.net-игры через наш лаунчер Battle.net (без Steam,
    /// в собственном префиксе под выбранным Proton): `Battle.net Launcher.exe --exec=launch <код>`.
    /// Если лаунчер Battle.net ещё не установлен, откат на системную схему battlenet://.
    fn install(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError> {
        if !cfg!(windows) && !cfg.battlenet.use_proton {
            return Err(crate::battlenet_launcher::proton_disabled_error());
        }
        if let Ok(a) = crate::battlenet_launcher::launch_game_via_battlenet_action(cfg, game) {
            return Ok(a);
        }
        Ok(Action::OpenUrl { url: format!("battlenet://{}", product_code(game)) })
    }

    fn launch(&self, cfg: &Config, game: &Game) -> Result<Action, CoreError> {
        if !cfg!(windows) && !cfg.battlenet.use_proton {
            return Err(crate::battlenet_launcher::proton_disabled_error());
        }
        if let Ok(a) = crate::battlenet_launcher::launch_game_via_battlenet_action(cfg, game) {
            return Ok(a);
        }
        Ok(Action::OpenUrl { url: format!("battlenet://{}", product_code(game)) })
    }
}

fn product_code(game: &Game) -> String {
    product_code_of(game)
}

/// Код продукта Battle.net для игры (шорткат `WoW`, `WoWF`, `WoWC`, `WTCG`...).
pub fn product_code_of(game: &Game) -> String {
    game.extra
        .get("product_code")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&game.id)
        .to_string()
}

/* ---------------- веб-сессия аккаунта Battle.net (список купленных игр) ---------------- */

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct WebGame {
    pub code: String,
    pub title: String,
}

/// Подписка аккаунта Battle.net (account.battle.net/api/subs).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct SubInfo {
    /// Игра подписки, например «World of Warcraft».
    #[serde(default)]
    pub title: String,
    /// Продукт подписки, например «Subscription - 1 Month».
    #[serde(default)]
    pub product: String,
    /// Статус из API: ACTIVE / CANCELLED / EXPIRED ...
    #[serde(default)]
    pub status: String,
    /// Дата окончания (unix ms, 0 = неизвестно).
    #[serde(default)]
    pub expires_ms: i64,
}

impl SubInfo {
    /// Активна ли подписка на момент now_secs (unix-секунды).
    pub fn active(&self, now_secs: i64) -> bool {
        if matches!(self.status.to_ascii_uppercase().as_str(), "TERMINATED" | "REFUNDED" | "EXPIRED") {
            return false;
        }
        self.expires_ms > now_secs.saturating_mul(1000)
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct WebCache {
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub games: Vec<WebGame>,
    /// Подписки аккаунта (нужны для статуса: WoW: Forever и Classic работают по подписке).
    #[serde(default)]
    pub subscriptions: Vec<SubInfo>,
    /// Сырой JSON ответа games-and-subs (чтобы можно было уточнить разбор без повторного входа).
    #[serde(default)]
    pub raw: String,
}

pub fn web_cache_path() -> PathBuf {
    crate::paths::data_dir().join("battlenet-web.json")
}

pub fn load_web_cache() -> Option<WebCache> {
    let text = std::fs::read_to_string(web_cache_path()).ok()?;
    let mut cache: WebCache = serde_json::from_str(&text).ok()?;
    // Авто-миграция: если сырой ответ сохранён, разбираем его актуальным парсером;
    // если результат отличается (старый парсер не знал формата gameAccounts, либо
    // появились режимы WoW: Forever/Classic) — обновляем файл.
    if !cache.raw.trim().is_empty() {
        let games = parse_games_and_subs(&cache.raw);
        if !games.is_empty() && games != cache.games {
            cache.games = games;
            let _ = save_web_cache(&cache);
        }
    }
    Some(cache)
}

pub fn save_web_cache(cache: &WebCache) -> Result<(), CoreError> {
    let p = web_cache_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(p, serde_json::to_string_pretty(cache)?)?;
    Ok(())
}

/// Разбор ответа account.battle.net/api/games-and-subs.
/// Реальный формат (проверено 15.12.2026):
///   {"gameAccounts":[{"titleId":5730135,"localizedGameName":"World of Warcraft®: World of Warcraft®: Midnight™",
///     "gameAccountName":"WoW1","gameAccountUniqueId":{"gameAccountId":...,"programId":...},
///     "regionalGameFranchiseIconFilename":"world-of-warcraft.svg","displayOrder":1,...}, ...]}
/// Отдаёт игры по `gameAccounts` (код продукта — по значку франшизы/названию, WoW раскладывается
/// на режимы WoW / WoW: Forever / WoW Classic), а если такого массива нет — прежний гибкий поиск.
pub fn parse_games_and_subs(json: &str) -> Vec<WebGame> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let mut out: Vec<WebGame> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    if let Some(accounts) = v.get("gameAccounts").and_then(|a| a.as_array()) {
        // Сначала игровые аккаунты с меньшим displayOrder (основные/розничные), потом остальные.
        let mut items: Vec<&serde_json::Value> = accounts.iter().collect();
        items.sort_by_key(|it| it.get("displayOrder").and_then(|x| x.as_i64()).unwrap_or(i64::MAX));
        for it in items {
            let raw_title = it
                .get("localizedGameName")
                .and_then(|x| x.as_str())
                .or_else(|| it.get("gameName").and_then(|x| x.as_str()))
                .unwrap_or("")
                .trim();
            if raw_title.is_empty() {
                continue;
            }
            let title = clean_bt_title(raw_title);
            let icon = it
                .get("regionalGameFranchiseIconFilename")
                .and_then(|x| x.as_str())
                .unwrap_or("");
            let account_name = it.get("gameAccountName").and_then(|x| x.as_str()).unwrap_or("");
            let code = product_code_for(&title, icon, account_name, it.get("titleId").and_then(|x| x.as_i64()));
            if code.is_empty() {
                continue;
            }
            if seen.insert(code.to_lowercase()) {
                out.push(WebGame { code, title });
            }
        }
        if !out.is_empty() {
            return expand_wow_modes(out);
        }
    }
    collect_games(&v, &mut out, &mut seen);
    out
}

/// Один WoW-аккаунт даёт несколько запускаемых продуктов (шорткаты Battle.net):
///   WoW  — розничный World of Warcraft (сейчас Midnight),
///   WoWF — World of Warcraft: Forever,
///   WoWC — World of Warcraft Classic.
/// Если среди игр аккаунта есть WoW, добавляем недостающие режимы отдельными карточками.
/// Доступ к Forever и Classic даёт подписка WoW (см. `subscription_note`).
fn expand_wow_modes(games: Vec<WebGame>) -> Vec<WebGame> {
    let has_wow = games.iter().any(|g| {
        let c = g.code.to_ascii_lowercase();
        c == "wow" || c == "wowf" || c == "wowc" || c == "wow_classic" || c == "wow_classic_era"
            || g.title.to_ascii_lowercase().contains("world of warcraft")
    });
    if !has_wow {
        return games;
    }
    let mut retail: Option<WebGame> = None;
    let mut forever: Option<WebGame> = None;
    let mut classic: Option<WebGame> = None;
    let mut others: Vec<WebGame> = Vec::new();
    for g in games {
        match g.code.to_ascii_lowercase().as_str() {
            "wow" => {
                if retail.is_none() {
                    retail = Some(g);
                }
            }
            "wowf" | "wow_forever" => {
                if forever.is_none() {
                    forever = Some(WebGame { code: "WoWF".into(), ..g });
                }
            }
            "wowc" | "wow_classic" | "wow_classic_era" => {
                if classic.is_none() {
                    classic = Some(WebGame { code: "WoWC".into(), ..g });
                }
            }
            _ => others.push(g),
        }
    }
    let mut out = Vec::new();
    out.push(retail.unwrap_or_else(|| WebGame { code: "WoW".into(), title: "World of Warcraft".into() }));
    out.push(forever.unwrap_or_else(|| WebGame { code: "WoWF".into(), title: "World of Warcraft: Forever".into() }));
    out.push(classic.unwrap_or_else(|| WebGame { code: "WoWC".into(), title: "World of Warcraft Classic".into() }));
    out.extend(others);
    out
}

/// Чистка названия из games-and-subs: убрать ®/™/© и дубль префикса
/// («World of Warcraft®: World of Warcraft®: Midnight™» -> «World of Warcraft: Midnight»).
fn clean_bt_title(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '®' | '™' | '©' | '℠'))
        .collect();
    let parts: Vec<String> = cleaned
        .split(':')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    let mut out: Vec<String> = Vec::new();
    for p in parts {
        if out.last().map(|last| last.eq_ignore_ascii_case(&p)).unwrap_or(false) {
            continue; // дубль подряд («World of Warcraft: World of Warcraft»)
        }
        out.push(p);
    }
    out.join(": ")
}

/// Код продукта Battle.net (шорткат для battlenet:// и --exec="launch <код>") для игры из веб-аккаунта:
/// по названию/значку франшизы, затем разумный фолбэк.
fn product_code_for(title: &str, icon: &str, account_name: &str, title_id: Option<i64>) -> String {
    let ic = icon.to_ascii_lowercase();
    let t = title.to_ascii_lowercase();
    // WoW: один игровой аккаунт — несколько режимов-продуктов.
    if ic.contains("world-of-warcraft") || t.contains("world of warcraft") {
        if t.contains("forever") {
            return "WoWF".into();
        }
        if t.contains("classic") || t.contains("era") || t.contains("season") {
            return "WoWC".into();
        }
        return "WoW".into();
    }
    let icon_code = if ic.contains("hearthstone") {
        Some("WTCG")
    } else if ic.contains("overwatch") {
        Some("Pro")
    } else if ic.contains("diablo-iv") || ic.contains("diablo4") || ic.contains("diablo-4") {
        Some("Fen")
    } else if ic.contains("diablo-iii") || ic.contains("diablo3") || ic.contains("diablo-3") {
        Some("D3")
    } else if ic.contains("diablo-ii") || ic.contains("diablo2") {
        Some("OSI")
    } else if ic.contains("heroes") {
        Some("Hero")
    } else if ic.contains("starcraft-ii") || ic.contains("starcraft2") {
        Some("S2")
    } else if ic.contains("starcraft") {
        Some("S1")
    } else if ic.contains("warcraft-iii") || ic.contains("warcraft3") || ic.contains("warcraft-3") {
        Some("W3")
    } else if ic.contains("destiny") {
        Some("DST2")
    } else {
        None
    };
    if let Some(c) = icon_code {
        return c.to_string();
    }
    if t.contains("hearthstone") {
        return "WTCG".into();
    }
    if t.contains("overwatch") {
        return "Pro".into();
    }
    if t.contains("diablo iv") || t.contains("diablo 4") {
        return "Fen".into();
    }
    if t.contains("diablo iii") || t.contains("diablo 3") {
        return "D3".into();
    }
    if t.contains("diablo ii") || t.contains("diablo 2") {
        return "OSI".into();
    }
    if t.contains("heroes of the storm") {
        return "Hero".into();
    }
    if t.contains("starcraft ii") || t.contains("starcraft 2") {
        return "S2".into();
    }
    if t.contains("starcraft") {
        return "S1".into();
    }
    if t.contains("warcraft iii") || t.contains("warcraft 3") {
        return "W3".into();
    }
    // Фолбэк: игровой аккаунт (лат. буквы/цифры) или titleId.
    let acc: String = account_name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    if acc.len() >= 2 && !acc.chars().all(|c| c.is_ascii_digit()) {
        return acc;
    }
    if let Some(id) = title_id {
        if id > 0 {
            return id.to_string();
        }
    }
    // Последний вариант: слаг из названия.
    let slug: String = title
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    slug.trim_matches('-').to_string()
}

/// battleTag из account.battle.net/api/user: {"battleTag":{"name":"GodDan","code":"21131"}} -> "GodDan#21131".
pub fn parse_user_tag(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let bt = v.get("battleTag")?;
    if let Some(s) = bt.as_str() {
        let s = s.trim();
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    let obj = bt.as_object()?;
    let name = obj.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
    if name.is_empty() {
        return None;
    }
    let code = obj
        .get("code")
        .and_then(|x| x.as_str().map(|s| s.to_string()).or_else(|| x.as_i64().map(|n| n.to_string())))
        .unwrap_or_default();
    Some(if code.is_empty() { name.to_string() } else { format!("{name}#{code}") })
}

/// Подписки из ответа account.battle.net/api/subs (accountSubscriptions[]).
pub fn parse_subscriptions(json: &str) -> Vec<SubInfo> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let Some(arr) = v.get("accountSubscriptions").and_then(|x| x.as_array()) else { return Vec::new() };
    let mut out = Vec::new();
    for s in arr {
        let title = s
            .get("localizedGameTitle")
            .and_then(|x| x.as_str())
            .map(clean_bt_title)
            .unwrap_or_default();
        let product = s
            .get("localizedSubscriptionProductName")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let status = s.get("subscriptionStatus").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let expires_ms = s.get("expires").and_then(|x| x.as_i64()).unwrap_or(0);
        if title.is_empty() && product.is_empty() {
            continue;
        }
        out.push(SubInfo { title, product, status, expires_ms });
    }
    out
}

/// Текст о подписках для статуса: «World of Warcraft: Subscription - 1 Month неактивна (истекла 2026-06-25)».
pub fn subscription_note(subs: &[SubInfo]) -> Option<String> {
    if subs.is_empty() {
        return None;
    }
    let now = crate::playtime::now_epoch();
    let date = |ms: i64| -> String {
        if ms <= 0 {
            String::from("н/д")
        } else {
            crate::auth::iso_utc(ms / 1000).chars().take(10).collect()
        }
    };
    let mut parts = Vec::new();
    for s in subs {
        let who = if s.title.is_empty() { "Подписка".to_string() } else { s.title.clone() };
        if s.active(now) {
            parts.push(format!("{who}: {} активна до {}", s.product, date(s.expires_ms)));
        } else {
            parts.push(format!("{who}: {} неактивна (истекла {})", s.product, date(s.expires_ms)));
        }
    }
    Some(parts.join("; "))
}

const TITLE_KEYS: &[&str] = &["title", "name", "productTitle", "displayName", "gameName", "localizedName", "localizedGameName"];
const CODE_KEYS: &[&str] = &["productCode", "product", "code", "gameCode", "productId", "id", "uid", "slug"];

fn collect_games(v: &serde_json::Value, out: &mut Vec<WebGame>, seen: &mut std::collections::HashSet<String>) {
    match v {
        serde_json::Value::Object(map) => {
            let title = TITLE_KEYS
                .iter()
                .find_map(|k| map.get(*k).and_then(|x| x.as_str()))
                .map(|s| s.trim().to_string());
            let code = CODE_KEYS
                .iter()
                .find_map(|k| map.get(*k).and_then(|x| x.as_str()))
                .map(|s| s.trim().to_string());
            if let (Some(title), Some(code)) = (title, code) {
                let ok_code = (2..=32).contains(&code.len())
                    && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                    && !code.chars().all(|c| c.is_ascii_digit());
                if ok_code && !title.is_empty() && title.len() <= 80 && seen.insert(code.to_lowercase()) {
                    out.push(WebGame { code, title });
                }
            }
            for (_k, val) in map {
                collect_games(val, out, seen);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                collect_games(item, out, seen);
            }
        }
        _ => {}
    }
}

/// Разбор product.db (protobuf):
/// ProductDb { repeated ProductInstall product_installs = 1 }
/// ProductInstall { uid=1, product_code=2, settings=3 { install_path=1 }, cached_product_state=4 { base_product_state=1 { installed=1, playable=2, version=7 } } }
pub fn parse_product_db(data: &[u8]) -> Result<Vec<Game>, CoreError> {
    let top = protobuf::fields(data)?;
    let mut games = Vec::new();
    for (num, val) in top {
        if num != 1 {
            continue;
        }
        if let PbValue::Bytes(msg) = val {
            if let Some(g) = parse_install(msg)? {
                games.push(g);
            }
        }
    }
    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(games)
}

fn parse_install(msg: &[u8]) -> Result<Option<Game>, CoreError> {
    let f = protobuf::fields(msg)?;
    let uid = protobuf::str_field(&f, 1).unwrap_or("").trim().to_string();
    let code = protobuf::str_field(&f, 2).unwrap_or("").trim().to_string();
    if uid.is_empty() && code.is_empty() {
        return Ok(None);
    }

    let mut install_path: Option<String> = None;
    if let Some(settings) = protobuf::bytes_field(&f, 3) {
        let sf = protobuf::fields(settings)?;
        install_path = protobuf::str_field(&sf, 1)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
    }

    let mut installed = true;
    let mut version: Option<String> = None;
    if let Some(cached) = protobuf::bytes_field(&f, 4) {
        let cf = protobuf::fields(cached)?;
        if let Some(base) = protobuf::bytes_field(&cf, 1) {
            let bf = protobuf::fields(base)?;
            if let Some(flag) = protobuf::varint_field(&bf, 1) {
                installed = flag != 0;
            }
            version = protobuf::str_field(&bf, 7).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        }
    }

    let id = if uid.is_empty() { code.clone() } else { uid.clone() };
    let launch_code = if code.is_empty() { id.clone() } else { code.clone() };
    let title = battlenet_title(&launch_code, &id);
    let mut g = Game::new(Store::Battlenet, id, title);
    g.installed = installed;
    g.install_path = install_path;
    g.source = Some(LibrarySource::Local);
    let mut extra = json!({ "product_code": launch_code });
    if let Some(v) = version {
        extra["version"] = json!(v);
    }
    g.extra = extra;
    Ok(Some(g))
}

/// Человеческие названия по коду продукта Battle.net (список как у Lutris).
pub fn battlenet_title(product_code: &str, uid: &str) -> String {
    let key = product_code.to_ascii_lowercase();
    let title = match key.as_str() {
        "wow" => "World of Warcraft",
        "wowf" | "wow_forever" => "World of Warcraft: Forever",
        "wowc" | "wow_classic" | "wow_classic_era" => "World of Warcraft Classic",
        "wow_wow_classic" => "World of Warcraft Classic",
        "pro" | "prometheus" => "Overwatch",
        "d3" | "diablo3" | "d3cn" => "Diablo III",
        "fen" | "fenris" => "Diablo IV",
        "w3" | "w3roc" | "w3tft" => "Warcraft III",
        "s1" | "sca" => "StarCraft",
        "s2" => "StarCraft II",
        "wtcg" | "hs_beta" => "Hearthstone",
        "hero" | "heroes" => "Heroes of the Storm",
        "vipr" | "viper" => "Call of Duty: Black Ops 4",
        "odin" => "Call of Duty: Modern Warfare",
        "zeus" => "Call of Duty: Black Ops Cold War",
        "lazr" | "lazarus" => "Call of Duty: MW2 Campaign Remastered",
        "rtro" => "Blizzard Arcade Collection",
        "wlby" => "Crash Bandicoot 4: It's About Time",
        "osi" => "Diablo II: Resurrected",
        "fore" => "Call of Duty: Vanguard",
        "d2" => "Diablo II",
        "d2lod" => "Diablo II: Lord of Destruction",
        _ => {
            if uid.is_empty() {
                return product_code.to_string();
            }
            return uid.to_string();
        }
    };
    title.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pb_str(field: u32, s: &str) -> Vec<u8> {
        let mut out = vec![((field << 3) | 2) as u8, s.len() as u8];
        out.extend_from_slice(s.as_bytes());
        out
    }
    fn pb_varint(field: u32, v: u64) -> Vec<u8> {
        vec![((field << 3) | 0) as u8, v as u8]
    }
    fn pb_msg(field: u32, body: &[u8]) -> Vec<u8> {
        let mut out = vec![((field << 3) | 2) as u8, body.len() as u8];
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn parses_product_db_fixture() {
        let settings = pb_str(1, "C:/Games/Overwatch");
        let mut base = pb_varint(1, 1);
        base.extend(pb_varint(2, 1));
        base.extend(pb_str(7, "2.15.0"));
        let cached = pb_msg(1, &base);
        let mut install = pb_str(1, "prometheus");
        install.extend(pb_str(2, "Pro"));
        install.extend(pb_msg(3, &settings));
        install.extend(pb_msg(4, &cached));
        let db = pb_msg(1, &install);

        let games = parse_product_db(&db).unwrap();
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.store, Store::Battlenet);
        assert_eq!(g.id, "prometheus");
        assert_eq!(g.title, "Overwatch");
        assert!(g.installed);
        assert_eq!(g.install_path.as_deref(), Some("C:/Games/Overwatch"));
        assert_eq!(g.extra["product_code"], "Pro");
        assert_eq!(g.extra["version"], "2.15.0");

        let p = BattlenetProvider::new();
        let cfg = Config::default();
        assert_eq!(p.launch(&cfg, g).unwrap(), Action::OpenUrl { url: "battlenet://Pro".into() });
        assert_eq!(p.install(&cfg, g).unwrap(), Action::OpenUrl { url: "battlenet://Pro".into() });
        let _ = settings.len();
    }

    #[test]
    fn parses_real_games_and_subs_accounts() {
        // Реальный ответ account.battle.net/api/games-and-subs (аккаунт Мирослава, 15.12.2026)
        let raw = r#"{"gameAccounts":[
            {"titleId":1465140039,"localizedGameName":"Hearthstone\u00ae","gameAccountName":null,"gameAccountRegion":"EU","regionalGameFranchiseIconFilename":"hearthstone.svg","gameAccountStatus":"Good","displayOrder":100},
            {"titleId":5730135,"localizedGameName":"World of Warcraft\u00ae: World of Warcraft\u00ae: Midnight\u2122","gameAccountName":"WoW1","gameAccountRegion":"EU","regionalGameFranchiseIconFilename":"world-of-warcraft.svg","gameAccountStatus":"Inactive","displayOrder":1},
            {"titleId":5730135,"localizedGameName":"World of Warcraft Classic","gameAccountName":"WoW2","gameAccountRegion":"EU","regionalGameFranchiseIconFilename":"world-of-warcraft.svg","gameAccountStatus":"Good","displayOrder":2}
        ]}"#;
        let games = parse_games_and_subs(raw);
        let got: Vec<(String, String)> = games.iter().map(|g| (g.code.clone(), g.title.clone())).collect();
        assert_eq!(
            got,
            vec![
                ("WoW".to_string(), "World of Warcraft: Midnight".to_string()),
                ("WoWF".to_string(), "World of Warcraft: Forever".to_string()),
                ("WoWC".to_string(), "World of Warcraft Classic".to_string()),
                ("WTCG".to_string(), "Hearthstone".to_string()),
            ]
        );
        // Реальный ответ без Classic: режимы всё равно раскладываются на три продукта
        let raw2 = r#"{"gameAccounts":[
            {"titleId":5730135,"localizedGameName":"World of Warcraft\u00ae: World of Warcraft\u00ae: Midnight\u2122","regionalGameFranchiseIconFilename":"world-of-warcraft.svg","displayOrder":1},
            {"titleId":1465140039,"localizedGameName":"Hearthstone\u00ae","regionalGameFranchiseIconFilename":"hearthstone.svg","displayOrder":100}
        ]}"#;
        let g2 = parse_games_and_subs(raw2);
        assert_eq!(g2.len(), 4);
        assert_eq!(g2[1].code, "WoWF");
        assert_eq!(g2[2].code, "WoWC");
        assert_eq!(g2[3].code, "WTCG");
    }

    #[test]
    fn parses_user_tag_and_subscriptions() {
        let u = r#"{"accountId":470480149,"battleTag":{"name":"GodDan","code":"21131"},"countryCodeAlpha3":"UKR"}"#;
        assert_eq!(parse_user_tag(u).as_deref(), Some("GodDan#21131"));
        assert_eq!(parse_user_tag(r#"{"battleTag":"Some#1234"}"#).as_deref(), Some("Some#1234"));
        assert_eq!(parse_user_tag("{}"), None);

        let subs_json = r#"{"accountSubscriptions":[{"globalAccountSubscriptionId":"EU27228887","localizedSubscriptionProductName":"Subscription - 1 Month","subscriptionStatus":"CANCELLED","expires":1782400306000,"localizedGameTitle":"World of Warcraft\u00ae","titleId":5730135}]}"#;
        let subs = parse_subscriptions(subs_json);
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].title, "World of Warcraft");
        assert_eq!(subs[0].product, "Subscription - 1 Month");
        assert!(!subs[0].active(1_800_000_000), "подписка истекла в июне 2026");
        let note = subscription_note(&subs).unwrap();
        assert!(note.contains("неактивна") && note.contains("2026-06-25"), "note: {note}");

        let active = SubInfo { title: "World of Warcraft".into(), product: "Subscription - 1 Month".into(), status: "ACTIVE".into(), expires_ms: 1_800_000_000_000 };
        assert!(active.active(1_790_000_000));
        assert!(subscription_note(&[active]).unwrap().contains("активна"));
    }

    #[test]
    fn cleans_titles_and_maps_codes() {
        assert_eq!(clean_bt_title("Overwatch® 2™"), "Overwatch 2");
        assert_eq!(clean_bt_title("Diablo® IV™"), "Diablo IV");
        assert_eq!(product_code_for("World of Warcraft: Forever", "world-of-warcraft.svg", "WoW1", None), "WoWF");
        assert_eq!(product_code_for("World of Warcraft Classic", "world-of-warcraft.svg", "WoW1", None), "WoWC");
        assert_eq!(product_code_for("World of Warcraft: Midnight", "world-of-warcraft.svg", "WoW1", None), "WoW");
        assert_eq!(battlenet_title("WoWF", ""), "World of Warcraft: Forever");
        assert_eq!(product_code_for("Diablo IV", "diablo-iv.svg", "", None), "Fen");
        assert_eq!(product_code_for("Overwatch 2", "overwatch-2.svg", "", None), "Pro");
        assert_eq!(product_code_for("Unknown Game", "unknown.svg", "ABC123", None), "ABC123");
        assert_eq!(product_code_for("Some Other", "", "", Some(42)), "42");
        // Старый гибкий формат тоже работает
        let old = r#"{"games":[{"name":"Hearthstone","productCode":"WTCG"}]}"#;
        assert_eq!(parse_games_and_subs(old), vec![WebGame { code: "WTCG".into(), title: "Hearthstone".into() }]);
    }

    #[test]
    fn title_fallback() {
        assert_eq!(battlenet_title("foo", "bar"), "bar");
        assert_eq!(battlenet_title("", ""), "");
    }
}
