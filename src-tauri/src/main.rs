//! Tauri-оболочка 812GLauncher: тонкий слой между пиксельным UI и ядром launcher-core.
//! Вся логика магазинов, входа (OAuth/OpenID) и запуска живёт в ядре;
//! здесь только команды для UI, открытие браузера и запуск процессов.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use launcher_core::auth;
use launcher_core::config::Config;
use launcher_core::model::{Action, ProviderStatus, Store};
use launcher_core::net::UreqClient;
use launcher_core::paths;
use launcher_core::registry::Launcher;
use launcher_core::LibraryReport;
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// Загружает конфиг, обновляет истёкший токен Epic (если нужно) и сохраняет его.
fn load_config_and_refresh() -> Config {
    let mut cfg = Config::load(&paths::config_path()).unwrap_or_default();
    if let Ok(true) = auth::epic_refresh_if_needed(&UreqClient, &mut cfg.epic) {
        let _ = cfg.save(&paths::config_path());
    }
    cfg
}

fn build_launcher() -> Launcher {
    let cfg = load_config_and_refresh();
    Launcher::new(cfg, Arc::new(UreqClient))
}

#[derive(Serialize)]
struct ActionOutcome {
    action: Action,
    executed: bool,
    note: String,
}

#[tauri::command]
fn get_config() -> Result<Config, String> {
    Config::load(&paths::config_path()).map_err(|e| e.to_string())
}

/// Сохранение настроек из UI: в конфиге есть секреты (токены), их из UI не затираем.
#[tauri::command]
fn save_config(app: AppHandle, mut config: Config) -> Result<(), String> {
    let old = Config::load(&paths::config_path()).unwrap_or_default();
    config.overlay = config.overlay.normalized();
    // Токены и SteamID меняются только через команды входа/выхода, а не из формы настроек.
    config.steam.steam_id = old.steam.steam_id;
    config.steam.steam_name = old.steam.steam_name;
    config.steam.api_key = old.steam.api_key;
    config.epic.legendary_bin = old.epic.legendary_bin;
    config.epic.access_token = old.epic.access_token;
    config.epic.refresh_token = old.epic.refresh_token;
    config.epic.account_id = old.epic.account_id;
    config.epic.display_name = old.epic.display_name;
    config.epic.expires_epoch = old.epic.expires_epoch;
    config.save(&paths::config_path()).map_err(|e| e.to_string())?;
    refresh_overlay_window(&app);
    Ok(())
}

/// Как часто можно обновлять данные веб-аккаунта Battle.net (battleTag, подписки).
static LAST_BNET_REFRESH: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Обновляет battleTag и подписки Battle.net из сохранённой cookie профиля `bnet-web`
/// (подписка может измениться без повторного входа, например продление WoW).
/// Игры и сырой ответ не трогает; троттлинг 5 секунд.
fn refresh_battlenet_web(app: &AppHandle) {
    {
        let mut last = LAST_BNET_REFRESH.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = *last {
            if t.elapsed() < Duration::from_secs(5) {
                return;
            }
        }
        *last = Some(std::time::Instant::now());
    }
    let Some(mut cache) = launcher_core::providers::battlenet::load_web_cache() else { return };
    let cookie = read_cookies(app, "bnet-web", "account.battle.net");
    if cookie.trim().is_empty() {
        return;
    }
    let fetch = |url: &str| -> String {
        launcher_core::net::HttpClient::get_bytes_with_cookie(&UreqClient, url, &cookie)
            .ok()
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default()
    };
    let user_json = fetch("https://account.battle.net/api/user");
    let subs_json = fetch("https://account.battle.net/api/subs");
    let mut changed = false;
    if let Some(acc) = launcher_core::providers::battlenet::parse_user_tag(&user_json) {
        if acc != cache.account {
            cache.account = acc;
            changed = true;
        }
    }
    if !subs_json.trim().is_empty() {
        let subs = launcher_core::providers::battlenet::parse_subscriptions(&subs_json);
        if subs != cache.subscriptions {
            cache.subscriptions = subs;
            changed = true;
        }
    }
    if changed {
        let _ = launcher_core::providers::battlenet::save_web_cache(&cache);
        let mut cfg = Config::load(&paths::config_path()).unwrap_or_default();
        if cfg.battlenet.account != cache.account {
            cfg.battlenet.account = cache.account.clone();
            let _ = cfg.save(&paths::config_path());
        }
    }
}

#[tauri::command]
async fn statuses(app: AppHandle) -> Vec<ProviderStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        refresh_battlenet_web(&app);
        build_launcher().statuses()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
async fn library(app: AppHandle) -> LibraryReport {
    tauri::async_runtime::spawn_blocking(move || {
        refresh_battlenet_web(&app);
        build_launcher().library()
    })
    .await
    .unwrap_or_default()
}

/// Proton-сборки, установленные через Steam: для выпадающего списка в настройках.
#[tauri::command]
fn proton_tools() -> Vec<launcher_core::proton::ProtonTool> {
    let cfg = Config::load(&paths::config_path()).unwrap_or_default();
    launcher_core::proton::discover(&cfg)
}

/* ------------------------------------------------------------------ вход через OAuth/OpenID */

#[derive(Serialize)]
struct LoginResult {
    display_name: String,
}

/// Steam: OpenID-вход в браузере, локальный callback, проверка у Steam, сохранение SteamID.
#[tauri::command]
async fn steam_login() -> Result<LoginResult, String> {
    tauri::async_runtime::spawn_blocking(|| -> Result<LoginResult, String> {
        let http = UreqClient;
        let steam_id = auth::steam_login(&http, |url| {
            let _ = open_url(url);
        }, Duration::from_secs(300))
        .map_err(|e| e.to_string())?;
        let name = auth::steam_persona(&http, &steam_id).unwrap_or_default();
        let mut cfg = Config::load(&paths::config_path()).unwrap_or_default();
        cfg.steam.steam_id = steam_id.clone();
        cfg.steam.steam_name = name.clone();
        cfg.save(&paths::config_path()).map_err(|e| e.to_string())?;
        Ok(LoginResult { display_name: if name.is_empty() { steam_id } else { name } })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn steam_logout() -> Result<(), String> {
    let mut cfg = Config::load(&paths::config_path()).unwrap_or_default();
    cfg.steam.steam_id.clear();
    cfg.steam.steam_name.clear();
    cfg.save(&paths::config_path()).map_err(|e| e.to_string())
}

/// Epic: шаг 1. Возвращает URL входа Epic и сразу открывает его в браузере.
#[tauri::command]
fn epic_login_begin() -> Result<String, String> {
    let url = auth::epic_login_url();
    open_url(&url)?;
    Ok(url)
}

/// Epic: шаг 2. Пользователь вставил код авторизации со страницы Epic -> обмен на токены.
#[tauri::command]
async fn epic_login_finish(code: String) -> Result<LoginResult, String> {
    tauri::async_runtime::spawn_blocking(move || epic_login_finish_blocking(code))
        .await
        .map_err(|e| e.to_string())?
}

fn epic_login_finish_blocking(code: String) -> Result<LoginResult, String> {
    let http = UreqClient;
    let tokens = auth::epic_exchange_code(&http, &code).map_err(|e| e.to_string())?;
    let mut cfg = Config::load(&paths::config_path()).unwrap_or_default();
    auth::apply_epic_tokens(&mut cfg.epic, tokens);
    cfg.save(&paths::config_path()).map_err(|e| e.to_string())?;
    // Сессия для legendary (установка/запуск), чтобы он не требовал отдельного входа.
    let _ = auth::write_legendary_session(&cfg.epic);
    let name = {
        let n = cfg.epic.display_name.trim();
        if n.is_empty() { cfg.epic.account_id.clone() } else { n.to_string() }
    };
    Ok(LoginResult { display_name: name })
}

#[tauri::command]
fn epic_logout() -> Result<(), String> {
    let mut cfg = Config::load(&paths::config_path()).unwrap_or_default();
    cfg.epic.access_token.clear();
    cfg.epic.refresh_token.clear();
    cfg.epic.account_id.clear();
    cfg.epic.display_name.clear();
    cfg.epic.expires_epoch = 0;
    cfg.save(&paths::config_path()).map_err(|e| e.to_string())?;
    let user_json = auth::legendary_config_dir().join("user.json");
    let _ = std::fs::remove_file(user_json);
    Ok(())
}

/// Открывает внешнюю ссылку (страница получения ключа Steam и т.п.) в браузере.
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    open_url(&url)
}

/// Диалог выбора папки (для папки установки игр Epic). Возвращает путь или None при отмене.
/// Linux: zenity, иначе kdialog; Windows: FolderBrowserDialog через PowerShell; macOS: osascript.
#[tauri::command]
async fn pick_folder(start: Option<String>, title: Option<String>) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, String> {
        let start = start.unwrap_or_default();
        let start = start.trim().to_string();
        let title = title.unwrap_or_else(|| "ВЫБЕРИТЕ ПАПКУ ДЛЯ УСТАНОВКИ ИГР".into());
        #[cfg(target_os = "linux")]
        {
            let try_cmd = |prog: &str, args: Vec<String>| -> Option<Option<String>> {
                match Command::new(prog).args(&args).stdin(Stdio::null()).output() {
                    Ok(out) if out.status.success() => {
                        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        Some(if s.is_empty() { None } else { Some(s) })
                    }
                    Ok(_) => Some(None), // отмена пользователем (код 1)
                    Err(_) => None,     // программы нет
                }
            };
            let mut zargs: Vec<String> = vec!["--file-selection".into(), "--directory".into(), format!("--title={title}")];
            if !start.is_empty() {
                zargs.push(format!("--filename={}/", start.trim_end_matches('/')));
            }
            if let Some(res) = try_cmd("zenity", zargs) {
                return Ok(res);
            }
            let kargs: Vec<String> = vec![
                "--getexistingdirectory".into(),
                if start.is_empty() { ".".into() } else { start.clone() },
                title.clone(),
            ];
            if let Some(res) = try_cmd("kdialog", kargs) {
                return Ok(res);
            }
            return Err("не найден диалог выбора папки (zenity или kdialog); впишите путь вручную".into());
        }
        #[cfg(target_os = "windows")]
        {
            let ps = format!(
                "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.FolderBrowserDialog; $f.Description = '{}'; if ($f.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $f.SelectedPath }}",
                title.replace('\'', "''")
            );
            let out = Command::new("powershell")
                .args(["-NoProfile", "-STA", "-Command", &ps])
                .stdin(Stdio::null())
                .output()
                .map_err(|e| e.to_string())?;
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Ok(if s.is_empty() { None } else { Some(s) });
        }
        #[cfg(target_os = "macos")]
        {
            let script = format!("POSIX path of (choose folder with prompt \"{title}\")");
            let out = Command::new("osascript").args(["-e", &script]).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
            let s = String::from_utf8_lossy(&out.stdout).trim().trim_end_matches('/').to_string();
            return Ok(if s.is_empty() { None } else { Some(s) });
        }
        #[allow(unreachable_code)]
        Ok(None)
    })
    .await
    .map_err(|e| e.to_string())?
}

/* ------------------------------------------------------------------ профили пользователей */

#[tauri::command]
fn profiles_list() -> launcher_core::profiles::ProfilesData {
    launcher_core::profiles::load()
}

#[tauri::command]
fn profile_register(nickname: String) -> Result<launcher_core::profiles::Profile, String> {
    launcher_core::profiles::register(&nickname).map_err(|e| e.to_string())
}

#[tauri::command]
fn profile_switch(id: String) -> Result<launcher_core::profiles::Profile, String> {
    launcher_core::profiles::switch(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn profile_logout() -> Result<(), String> {
    launcher_core::profiles::logout().map_err(|e| e.to_string())
}

/// Состояния установок (опрос из UI раз в ~1.2 с во время установки).
#[tauri::command]
fn install_states() -> Vec<launcher_core::installs::InstallState> {
    launcher_core::installs::all()
}

/// Системные требования игры (кэшируются в requirements-cache.json):
/// Steam — appdetails, Epic — store-content по slug, Battle.net — нет данных.
#[tauri::command]
async fn game_requirements(
    store: String,
    id: String,
    title: String,
) -> Result<launcher_core::requirements::Requirements, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<launcher_core::requirements::Requirements, String> {
        let store = Store::parse(&store).ok_or_else(|| "неизвестный магазин".to_string())?;
        let key = format!("{}:{}", store.id(), id);
        if let Some(r) = launcher_core::requirements::get_cached(&key) {
            return Ok(r);
        }
        let http = UreqClient;
        let r = match store {
            Store::Steam => launcher_core::requirements::steam_requirements(&http, &id, "russian").map_err(|e| e.to_string())?,
            Store::Epic => launcher_core::requirements::epic_requirements(&http, &title).map_err(|e| e.to_string())?,
            Store::Battlenet => launcher_core::requirements::Requirements::empty("battlenet"),
        };
        launcher_core::requirements::put_cached(&key, &r);
        Ok(r)
    })
    .await
    .map_err(|e| e.to_string())?
}

/* ====================================================================== окно входа магазина + сессия

   Метод Hydra Launcher: вход выполняется в отдельном окне лаунчера с постоянным профилем.
   WebKit (Linux) хранит cookie этого окна в текстовом файле <data_dir>/steam-web/cookies
   (Netscape-формат, как у curl). После входа лаунчер сам читает оттуда cookie магазина
   (steamLoginSecure) и вызывает внутренний API магазина из Rust: JS и POST-формы в
   https-странице не нужны (их блокирует mixed content). */

fn desktop_ua() -> &'static str {
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
}

/// Открывает окно входа с отдельным профилем (cookie сохраняются между входами).
fn open_login_window(app: &AppHandle, title: &str, url: &str, dir_name: &str) -> Result<(), String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join(dir_name);
    let _ = std::fs::create_dir_all(&data_dir);
    if let Some(old) = app.get_webview_window("web-login") {
        let _ = old.close();
        std::thread::sleep(Duration::from_millis(300));
    }
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let app2 = app.clone();
    let title = title.to_string();
    let url = url.to_string();
    app.run_on_main_thread(move || {
        let res = (|| -> Result<(), String> {
            let parsed: tauri::Url = url.parse().map_err(|e| format!("адрес входа: {e}"))?;
            WebviewWindowBuilder::new(&app2, "web-login", WebviewUrl::External(parsed))
                .title(title)
                .inner_size(1000.0, 820.0)
                .user_agent(desktop_ua())
                .data_directory(data_dir)
                .build()
                .map(|_| ())
                .map_err(|e| e.to_string())
        })();
        let _ = tx.send(res);
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(20)).map_err(|_| "окно входа не создалось".to_string())?
}

fn close_login(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("web-login") {
        let _ = w.close();
    }
}

/// Cookie-заголовок для host из cookie-файла WebKit в папке профиля окна входа.
fn read_cookies(app: &AppHandle, dir_name: &str, host: &str) -> String {
    let Ok(base) = app.path().app_data_dir() else { return String::new() };
    let Ok(text) = std::fs::read_to_string(base.join(dir_name).join("cookies")) else { return String::new() };
    launcher_core::steam_store::cookie_header_from_netscape(&text, host)
}

/// Ждёт появления сессии в cookie-файле окна входа и получает данные через Rust-запрос.
fn wait_login_and_fetch<T>(
    app: &AppHandle,
    dir_name: &str,
    host: &str,
    ready: impl Fn(&str) -> bool,
    fetch: impl Fn(&str) -> Result<T, String>,
    timeout: Duration,
) -> Result<T, String> {
    let deadline = std::time::Instant::now() + timeout;
    let mut last_err = String::new();
    loop {
        if app.get_webview_window("web-login").is_none() {
            return Err("окно входа закрыто".into());
        }
        let header = read_cookies(app, dir_name, host);
        if ready(&header) {
            match fetch(&header) {
                Ok(v) => {
                    close_login(app);
                    return Ok(v);
                }
                Err(e) => last_err = e,
            }
        }
        if std::time::Instant::now() > deadline {
            close_login(app);
            return Err(if last_err.is_empty() {
                "время ожидания входа истекло (5 минут)".into()
            } else {
                format!("вход выполнен, но данные не получены: {last_err}")
            });
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

#[derive(Serialize)]
struct LoadResult {
    count: usize,
    account: String,
}

/// Steam: окно входа -> cookie магазина (steamLoginSecure) -> купленные игры (без ключей, как Hydra).
#[tauri::command]
async fn steam_store_login(app: AppHandle) -> Result<LoadResult, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<LoadResult, String> {
        let cfg = Config::load(&paths::config_path()).map_err(|e| e.to_string())?;
        let sid = cfg.steam.steam_id.trim().to_string();
        if sid.is_empty() {
            return Err("Сначала нажмите «ВОЙТИ ЧЕРЕЗ STEAM» (OpenID), затем «ПОДТЯНУТЬ БИБЛИОТЕКУ»: понадобится SteamID аккаунта".into());
        }
        let sid_num: u64 = sid.parse().map_err(|_| "некорректный SteamID в конфиге".to_string())?;
        open_login_window(&app, "ВХОД В STEAM", "https://store.steampowered.com/login/?redir=%2F", "steam-web")?;
        let games = wait_login_and_fetch(
            &app,
            "steam-web",
            "store.steampowered.com",
            |h| launcher_core::steam_store::has_steam_session(h),
            |h| {
                let g = launcher_core::steam_store::fetch_owned_games(&UreqClient, sid_num, h).map_err(|e| e.to_string())?;
                if g.is_empty() {
                    return Err("Steam ответил пустым списком: войдите в аккаунт, к которому относится SteamID".into());
                }
                Ok(g)
            },
            Duration::from_secs(300),
        )?;
        let count = games.len();
        launcher_core::steam_store::save_cache(&sid, &games).map_err(|e| e.to_string())?;
        Ok(LoadResult { count, account: cfg.steam.steam_name.clone() })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn find_json_string(raw: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let idx = raw.find(&pat)?;
    let rest = &raw[idx + pat.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let mut chars = after.chars();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    for c in chars {
        if c == '"' {
            break;
        }
        if c != '\\' {
            out.push(c);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Battle.net: окно входа на account.battle.net -> cookie сессии -> /api/games-and-subs.
#[tauri::command]
async fn battlenet_login(app: AppHandle) -> Result<LoadResult, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<LoadResult, String> {
        open_login_window(&app, "ВХОД В BATTLE.NET", "https://account.battle.net/", "bnet-web")?;
        let raw = wait_login_and_fetch(
            &app,
            "bnet-web",
            "account.battle.net",
            |h| !h.is_empty() && h.contains('='),
            |h| {
                let bytes = launcher_core::net::HttpClient::get_bytes_with_cookie(
                    &UreqClient,
                    "https://account.battle.net/api/games-and-subs",
                    h,
                )
                .map_err(|e| e.to_string())?;
                let text = String::from_utf8_lossy(&bytes).to_string();
                let t = text.trim();
                if !(t.starts_with('{') || t.starts_with('[')) {
                    return Err("ответ аккаунта не JSON (вход не завершён)".into());
                }
                Ok(text)
            },
            Duration::from_secs(300),
        )?;
        // Доп. данные аккаунта тем же cookie: battleTag (/api/user) и подписки (/api/subs).
        // Подписка WoW важна: WoW: Forever и WoW Classic работают по ней.
        let cookie = read_cookies(&app, "bnet-web", "account.battle.net");
        let fetch_json = |url: &str| -> String {
            launcher_core::net::HttpClient::get_bytes_with_cookie(&UreqClient, url, &cookie)
                .ok()
                .map(|b| String::from_utf8_lossy(&b).to_string())
                .unwrap_or_default()
        };
        let user_json = fetch_json("https://account.battle.net/api/user");
        let subs_json = fetch_json("https://account.battle.net/api/subs");
        let games = launcher_core::providers::battlenet::parse_games_and_subs(&raw);
        let account = launcher_core::providers::battlenet::parse_user_tag(&user_json)
            .or_else(|| find_json_string(&raw, "battleTag"))
            .or_else(|| find_json_string(&raw, "displayName"))
            .unwrap_or_default();
        let subscriptions = launcher_core::providers::battlenet::parse_subscriptions(&subs_json);
        if games.is_empty() {
            let cache = launcher_core::providers::battlenet::WebCache {
                account: account.clone(),
                games: Vec::new(),
                subscriptions,
                raw: raw.clone(),
            };
            let _ = launcher_core::providers::battlenet::save_web_cache(&cache);
            return Err(format!(
                "Battle.net ответил ({} байт), но список игр не распознан. Данные сохранены в battlenet-web.json",
                raw.len()
            ));
        }
        let count = games.len();
        let cache = launcher_core::providers::battlenet::WebCache { account: account.clone(), games, subscriptions, raw };
        launcher_core::providers::battlenet::save_web_cache(&cache).map_err(|e| e.to_string())?;
        let mut cfg = Config::load(&paths::config_path()).unwrap_or_default();
        cfg.battlenet.account = account.clone();
        cfg.save(&paths::config_path()).map_err(|e| e.to_string())?;
        Ok(LoadResult { count, account })
    })
    .await
    .map_err(|e| e.to_string())?
}

/* ------------------------------------------------------------------ игры */

#[tauri::command]
async fn install_game(
    store: String,
    id: String,
    components: Option<Vec<String>>,
    languages: Option<Vec<String>>,
) -> Result<ActionOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        run_action("install", &store, &id, components, languages)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn launch_game(store: String, id: String) -> Result<ActionOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || run_action("launch", &store, &id, None, None))
        .await
        .map_err(|e| e.to_string())?
}

/// Прямой запуск игры Battle.net без лаунчера Battle.net и без Steam
/// (wine выбранного Proton + exe игры). Для остальных магазинов = обычный launch.
#[tauri::command]
async fn launch_direct(store: String, id: String) -> Result<ActionOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || run_action("launch_direct", &store, &id, None, None))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct BnetLauncherInfo {
    installed: bool,
    exe: String,
    prefix: String,
    base: String,
    bnet_dir: String,
    /// Какой сборкой Proton реально запускается Battle.net (Experimental заменяется на стабильный).
    proton: String,
}

/// Состояние лаунчера Battle.net в нашем префиксе (для настроек: установлен / путь / папка).
#[tauri::command]
fn battlenet_launcher_status() -> BnetLauncherInfo {
    let cfg = Config::load(&paths::config_path()).unwrap_or_default();
    let exe = launcher_core::battlenet_launcher::find_launcher_exe(&cfg);
    BnetLauncherInfo {
        installed: exe.is_some(),
        exe: exe.map(|p| p.display().to_string()).unwrap_or_default(),
        prefix: launcher_core::battlenet_launcher::prefix_dir(&cfg).display().to_string(),
        base: launcher_core::battlenet_launcher::base_dir(&cfg).display().to_string(),
        bnet_dir: launcher_core::battlenet_launcher::bnet_dir(&cfg).display().to_string(),
        proton: launcher_core::battlenet_launcher::proton_used_name(&cfg),
    }
}

/// «ОТКРЫТЬ BATTLE.NET»: запуск самого Battle.net через Proton с `--in-process-gpu`
/// (в Proton Experimental вместо него берётся стабильный Proton: иначе окно входа пустое).
#[tauri::command]
async fn battlenet_open() -> Result<ActionOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<ActionOutcome, String> {
        let cfg = load_config_and_refresh();
        let action = launcher_core::battlenet_launcher::launch_battlenet_action(&cfg).map_err(|e| e.to_string())?;
        execute(&action)?;
        let proton = launcher_core::battlenet_launcher::proton_used_name(&cfg);
        Ok(ActionOutcome {
            action,
            executed: true,
            note: format!("Battle.net запущен (Proton: {proton})"),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// «ЗАКРЫТЬ BATTLE.NET»: kills все процессы в Wine-префиксе Battle.net (wineserver -k),
/// закрывает и зависшее окно.
#[tauri::command]
async fn battlenet_stop() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let cfg = load_config_and_refresh();
        launcher_core::battlenet_launcher::stop_battlenet(&cfg).map_err(|e| e.to_string())?;
        Ok("Battle.net и его процессы закрыты".into())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct BnetInstallOutcome {
    installer: String,
    note: String,
}

/// Кнопка «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET»: скачивает официальный установщик в
/// <база>/Battle.net/ (та же папка, что для Epic: downloads.install_dir или ~/Games),
/// создаёт Wine-префикс под выбранным Proton и запускает установщик (--lang=ruRU --installpath=...).
#[tauri::command]
async fn battlenet_install() -> Result<BnetInstallOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<BnetInstallOutcome, String> {
        let cfg = load_config_and_refresh();
        let (action, installer) =
            launcher_core::battlenet_launcher::install_action(&cfg, &UreqClient).map_err(|e| e.to_string())?;
        execute(&action)?;
        Ok(BnetInstallOutcome {
            installer: installer.display().to_string(),
            note: "Установщик Battle.net скачан и запущен под Proton. Пройдите установку в открывшемся окне".into(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Дополнительные компоненты и языки установки Epic (selective downloads).
/// Список берётся из API legendary.gl (свежие данные, кэш на диске), при
/// отсутствии сети — встроенные. Пустые списки — у игры SDL нет.
#[tauri::command]
async fn epic_components(id: String) -> launcher_core::components::EpicOptions {
    tauri::async_runtime::spawn_blocking(move || {
        launcher_core::components::refresh_options(&UreqClient, &id)
    })
    .await
    .unwrap_or_default()
}

/// Steam-игры без окна Steam: если клиент не запущен, поднимаем его скрыто (`steam -silent`),
/// ждём готовности (pid из steam.pid + 4 с на логин) и возвращаем true. Дальше обычный путь
/// `steam://run/<appid>` срабатывает в уже работающем клиенте, окно Steam не появляется
/// (проверено 15.12.2026: `steam -silent` + `steam steam://run/1324780` → открылось только окно игры).
/// Если Steam уже запущен, ничего не делаем (false). Если бинарник steam не найден — false (старый путь).
#[cfg(target_os = "linux")]
fn ensure_steam_silent() -> Result<bool, String> {
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let pid_alive = || -> bool {
        for rel in [".steam/steam.pid", ".local/share/Steam/steam.pid"] {
            let p = home.join(rel);
            if let Ok(txt) = std::fs::read_to_string(&p) {
                if let Ok(pid) = txt.trim().parse::<u32>() {
                    let dir = format!("/proc/{pid}");
                    if std::path::Path::new(&dir).is_dir() {
                        if let Ok(cmd) = std::fs::read(format!("/proc/{pid}/cmdline")) {
                            if String::from_utf8_lossy(&cmd).contains("steam") {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    };
    if pid_alive() {
        return Ok(false);
    }
    let mut bin: Option<PathBuf> = None;
    for cand in ["/usr/sbin/steam", "/usr/bin/steam", "/usr/games/steam", "/snap/bin/steam"] {
        let p = PathBuf::from(cand);
        if p.is_file() {
            bin = Some(p);
            break;
        }
    }
    let Some(bin) = bin else { return Ok(false) };
    let mut steam_cmd = Command::new(&bin);
    steam_cmd.arg("-silent");
    apply_mangohud_env(&mut steam_cmd);
    steam_cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("не удалось запустить steam -silent: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(90);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(500));
        if pid_alive() {
            break;
        }
    }
    if !pid_alive() {
        return Err("Steam не запустился за 90 с".into());
    }
    // Даём клиенту догрузить профиль/друзей, чтобы steam://run не потерялся.
    std::thread::sleep(Duration::from_secs(4));
    Ok(true)
}

#[cfg(not(target_os = "linux"))]
fn ensure_steam_silent() -> Result<bool, String> {
    Ok(false)
}

/* =====================================================================================
   Плагин внутриигрового оверлея: прозрачное полноэкранное окно `overlay` поверх игры,
   клики проходят сквозь (set_ignore_cursor_events), углы и раскладка — через CSS.
   Горячая клавиша Shift+Num 8: регистрация действия в KDE KGlobalAccel (D-Bus) и
   прослушивание сигнала globalShortcutPressed через dbus-monitor.
   ===================================================================================== */

/// Время, до которого оверлей показывается как «предпросмотр» после горячей клавиши вне игры.
static OVERLAY_PREVIEW_UNTIL: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

fn overlay_config_now() -> launcher_core::config::OverlayConfig {
    Config::load(&paths::config_path())
        .unwrap_or_default()
        .overlay
        .normalized()
}

/// Сессии (store:id), для которых процесс игры уже реально видели живым:
/// после его исчезновения оверлей гасится сразу, без 12-секундного ожидания.
static OVERLAY_SEEN_ALIVE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn overlay_should_show(cfg: &launcher_core::config::OverlayConfig) -> bool {
    if !cfg.enabled || !cfg.visible {
        return false;
    }
    let preview = OVERLAY_PREVIEW_UNTIL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map(|t| std::time::Instant::now() < t)
        .unwrap_or(false);
    if preview {
        return true;
    }
    let sessions = launcher_core::playtime::load().sessions;
    if sessions.is_empty() {
        let mut seen = OVERLAY_SEEN_ALIVE.lock().unwrap_or_else(|e| e.into_inner());
        seen.clear();
        return false;
    }
    let now = launcher_core::playtime::now_epoch();
    let mut seen = OVERLAY_SEEN_ALIVE.lock().unwrap_or_else(|e| e.into_inner());
    seen.retain(|k| sessions.contains_key(k));
    // Сессия жива, пока существует процесс игры. Если процесс уже видели живым и он пропал,
    // оверлей скрывается сразу; короткая отстрочка нужна только до первого появления процесса.
    for (key, s) in &sessions {
        if launcher_core::playtime::process_alive(&s.keyword) {
            if !seen.contains(key) {
                seen.push(key.clone());
            }
            return true;
        }
    }
    for (key, s) in &sessions {
        if !seen.contains(key) && now - s.started < 12 {
            return true;
        }
    }
    false
}

/// Показать/скрыть окно оверлея по текущим настройкам.
fn refresh_overlay_window(app: &AppHandle) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window("overlay") else { return };
    let cfg = overlay_config_now();
    let show = overlay_should_show(&cfg);
    let currently = w.is_visible().unwrap_or(false);
    if show && !currently {
        let _ = w.set_always_on_top(true);
        let _ = w.set_fullscreen(true);
        let _ = w.show();
        // set_ignore_cursor_events на Linux требует уже созданного GdkWindow (иначе panic в tao),
        // поэтому включаем «прозрачность для кликов» после показа окна.
        let app_for_click = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(350));
            if let Some(win) = app_for_click.get_webview_window("overlay") {
                if win.is_visible().unwrap_or(false) {
                    let _ = win.set_ignore_cursor_events(true);
                }
            }
        });
    } else if !show && currently {
        let _ = w.hide();
    }
}

/// Переключить видимость оверлея (горячая клавиша или кнопка в настройках):
/// меняет overlay.visible, сохраняет конфиг и показывает предпросмотр на 8 секунд вне игры.
fn toggle_overlay_quick(app: &AppHandle) -> Result<bool, String> {
    let mut config = Config::load(&paths::config_path()).unwrap_or_default();
    config.overlay = config.overlay.normalized();
    if !config.overlay.enabled {
        return Err("плагин оверлея выключен в настройках".into());
    }
    config.overlay.visible = !config.overlay.visible;
    config.save(&paths::config_path()).map_err(|e| e.to_string())?;
    {
        let mut p = OVERLAY_PREVIEW_UNTIL.lock().unwrap_or_else(|e| e.into_inner());
        *p = if config.overlay.visible {
            Some(std::time::Instant::now() + Duration::from_secs(8))
        } else {
            None
        };
    }
    refresh_overlay_window(app);
    Ok(config.overlay.visible)
}

#[derive(Serialize)]
struct OverlayPoll {
    config: launcher_core::config::OverlayConfig,
    metrics: launcher_core::overlay::OverlayMetrics,
    accent: String,
}

/// Опрос оверлеем: настройки + свежие метрики + цвет акцента лаунчера.
/* ------------------------------------------------------------------ окно запуска (как в Steam) */

#[derive(Serialize, Clone, Default)]
struct StartupStatus {
    phase: String,
    percent: f32,
    downloaded_mb: f64,
    total_mb: f64,
    offline: bool,
    message: String,
}

static STARTUP_STATUS: std::sync::Mutex<Option<StartupStatus>> = std::sync::Mutex::new(None);
static STARTUP_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn set_startup(phase: &str, message: &str, percent: f32, downloaded: u64, total: u64, offline: bool) {
    let mut guard = STARTUP_STATUS.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(StartupStatus {
        phase: phase.to_string(),
        percent: percent.clamp(0.0, 100.0),
        downloaded_mb: downloaded as f64 / (1024.0 * 1024.0),
        total_mb: total as f64 / (1024.0 * 1024.0),
        offline,
        message: message.to_string(),
    });
}

/// Статус запуска для окна splash (опрос каждые ~180 мс).
#[tauri::command]
fn startup_status() -> StartupStatus {
    STARTUP_STATUS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| StartupStatus {
            phase: "checking".into(),
            message: "ЗАПУСК...".into(),
            ..Default::default()
        })
}

#[cfg(target_os = "linux")]
fn update_install_supported() -> bool {
    std::env::var("APPIMAGE")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}
#[cfg(target_os = "windows")]
fn update_install_supported() -> bool {
    !cfg!(debug_assertions)
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn update_install_supported() -> bool {
    false
}

/// Показать главное окно и закрыть splash (вызывается с любого потока).
fn finish_startup_ui(app: &AppHandle) {
    let app_thread = app.clone();
    let app_show = app.clone();
    let _ = app_thread.run_on_main_thread(move || {
        if let Some(main) = app_show.get_webview_window("main") {
            let _ = main.show();
            let _ = main.set_focus();
        }
        if let Some(splash) = app_show.get_webview_window("splash") {
            let _ = splash.close();
        }
    });
}

fn startup_soft_fail(app: &AppHandle, message: &str) {
    set_startup("error", message, 100.0, 0, 0, true);
    std::thread::sleep(Duration::from_millis(1600));
    finish_startup_ui(app);
}

fn startup_worker(app: AppHandle) {
    let current = app.package_info().version.to_string();
    let platform = launcher_core::update::current_platform();
    let attempts = 5u32;
    let mut check = None;
    let mut last_error = String::new();
    for attempt in 1..=attempts {
        set_startup(
            "checking",
            &format!("ПОИСК СЕТИ И ПРОВЕРКА ОБНОВЛЕНИЙ... ПОПЫТКА {attempt}/{attempts}"),
            6.0 + (attempt as f32 / attempts as f32) * 16.0,
            0,
            0,
            false,
        );
        match launcher_core::update::check_update_with_timeout(
            &current,
            platform,
            Duration::from_millis(2500),
        ) {
            Ok(c) => {
                check = Some(c);
                break;
            }
            Err(e) => {
                let msg = e.to_string();
                // 404 от releases/latest/download означает, что релизов ещё нет: это не офлайн.
                if msg.contains("http 404") {
                    set_startup("done", "СКАНИРОВАНИЕ ЗАВЕРШЕНО", 100.0, 0, 0, false);
                    std::thread::sleep(Duration::from_millis(500));
                    finish_startup_ui(&app);
                    return;
                }
                last_error = msg;
                if attempt < attempts {
                    std::thread::sleep(Duration::from_millis(1200));
                }
            }
        }
    }
    let check = match check {
        Some(c) => c,
        None => {
            eprintln!("[startup] сеть недоступна: {last_error}");
            set_startup(
                "offline",
                "НЕТ СЕТИ. ЗАПУСК В АВТОНОМНОМ РЕЖИМЕ",
                100.0,
                0,
                0,
                true,
            );
            std::thread::sleep(Duration::from_millis(1400));
            finish_startup_ui(&app);
            return;
        }
    };
    if !check.available {
        set_startup("done", "СКАНИРОВАНИЕ ЗАВЕРШЕНО", 100.0, 0, 0, false);
        std::thread::sleep(Duration::from_millis(450));
        finish_startup_ui(&app);
        return;
    }
    if !update_install_supported() {
        set_startup(
            "done",
            &format!(
                "ОБНОВЛЕНИЕ {} НАЙДЕНО. ЗАПУСК ИЗ ИСХОДНИКОВ: АВТОУСТАНОВКА НЕДОСТУПНА",
                check.latest_version
            ),
            100.0,
            0,
            0,
            false,
        );
        std::thread::sleep(Duration::from_millis(1100));
        finish_startup_ui(&app);
        return;
    }
    let asset = match check.asset {
        Some(a) => a,
        None => {
            set_startup(
                "done",
                "ДЛЯ ВАШЕЙ СИСТЕМЫ НЕТ ФАЙЛА ОБНОВЛЕНИЯ",
                100.0,
                0,
                0,
                false,
            );
            std::thread::sleep(Duration::from_millis(1100));
            finish_startup_ui(&app);
            return;
        }
    };
    let dir = paths::data_dir().join("updates");
    let version = check.latest_version.clone();
    set_startup(
        "downloading",
        &format!("СКАЧИВАНИЕ ОБНОВЛЕНИЯ {version}"),
        20.0,
        0,
        0,
        false,
    );
    let downloaded = launcher_core::update::download_asset(&asset, &dir, |done, total| {
        let pct = if total > 0 {
            20.0 + (done as f32 / total as f32) * 70.0
        } else {
            55.0
        };
        set_startup(
            "downloading",
            &format!("СКАЧИВАНИЕ ОБНОВЛЕНИЯ {version}"),
            pct,
            done,
            total,
            false,
        );
    });
    let downloaded = match downloaded {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[startup] обновление не скачано: {e}");
            startup_soft_fail(&app, "ОШИБКА ЗАГРУЗКИ ОБНОВЛЕНИЯ. АВТОНОМНЫЙ РЕЖИМ");
            return;
        }
    };
    set_startup("installing", "УСТАНОВКА ОБНОВЛЕНИЯ...", 95.0, 0, 0, false);

    #[cfg(target_os = "linux")]
    {
        let appimage = match std::env::var("APPIMAGE") {
            Ok(v) if !v.trim().is_empty() => v,
            _ => {
                startup_soft_fail(&app, "APPIMAGE НЕ НАЙДЕН. АВТОНОМНЫЙ РЕЖИМ");
                return;
            }
        };
        let script = match launcher_core::update::write_linux_apply_script(
            &dir,
            std::process::id(),
            &downloaded,
            std::path::Path::new(&appimage),
        ) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[startup] скрипт обновления: {e}");
                startup_soft_fail(&app, "ОШИБКА УСТАНОВКИ ОБНОВЛЕНИЯ. АВТОНОМНЫЙ РЕЖИМ");
                return;
            }
        };
        if let Err(e) = Command::new("/bin/sh")
            .arg(&script)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            eprintln!("[startup] запуск скрипта обновления: {e}");
            startup_soft_fail(&app, "ОШИБКА УСТАНОВКИ ОБНОВЛЕНИЯ. АВТОНОМНЫЙ РЕЖИМ");
            return;
        }
        set_startup("installing", "ПЕРЕЗАПУСК ЛАУНЧЕРА...", 100.0, 0, 0, false);
        std::thread::sleep(Duration::from_millis(900));
        app.exit(0);
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if let Err(e) = Command::new(&downloaded)
            .arg("/S")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn()
        {
            eprintln!("[startup] запуск установщика: {e}");
            startup_soft_fail(&app, "ОШИБКА УСТАНОВКИ ОБНОВЛЕНИЯ. АВТОНОМНЫЙ РЕЖИМ");
            return;
        }
        set_startup("installing", "ЗАПУСК УСТАНОВЩИКА...", 100.0, 0, 0, false);
        std::thread::sleep(Duration::from_millis(1200));
        app.exit(0);
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = downloaded;
        finish_startup_ui(&app);
    }
}

/// Вызывается из splash.html: запускает проверку обновлений в фоне.
#[tauri::command]
fn startup_begin(app: AppHandle) -> Result<(), String> {
    if STARTUP_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Ok(());
    }
    set_startup("checking", "ПРОВЕРКА ОБНОВЛЕНИЙ...", 4.0, 0, 0, false);
    let app_thread = app.clone();
    std::thread::spawn(move || startup_worker(app_thread));
    Ok(())
}

fn setup_splash(app: &tauri::App) {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    let win = WebviewWindowBuilder::new(app, "splash", WebviewUrl::App("splash.html".into()))
        .title("812GLauncher")
        .inner_size(460.0, 240.0)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .center()
        .visible(true)
        .build();
    if let Err(e) = win {
        eprintln!("[splash] окно запуска не создано: {e}");
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.show();
        }
    }
}

/* ------------------------------------------------------------------ обновления лаунчера */

#[derive(Serialize, Clone, Default)]
struct UpdateProgress {
    active: bool,
    percent: f32,
    downloaded_mb: f64,
    total_mb: f64,
    message: String,
}

static UPDATE_PROGRESS: std::sync::Mutex<Option<UpdateProgress>> = std::sync::Mutex::new(None);

fn set_update_progress(active: bool, downloaded: u64, total: u64, message: &str) {
    let mut guard = UPDATE_PROGRESS.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(UpdateProgress {
        active,
        percent: if total > 0 { (downloaded as f32 / total as f32 * 100.0).clamp(0.0, 100.0) } else { 0.0 },
        downloaded_mb: downloaded as f64 / (1024.0 * 1024.0),
        total_mb: total as f64 / (1024.0 * 1024.0),
        message: message.to_string(),
    });
}

/// Версия приложения из package info (для отображения в настройках).
#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Проверка обновлений через публичный репозиторий релизов (манифест latest.json).
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<launcher_core::update::UpdateCheck, String> {
    let current = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        launcher_core::update::check_update(
            &current,
            launcher_core::update::current_platform(),
            &UreqClient,
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// Скачать обновление, проверить SHA-256 и установить.
/// Linux: подменить AppImage и перезапустить лаунчер. Windows: запустить тихий установщик NSIS.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<String, String> {
    set_update_progress(false, 0, 0, "");
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let current = app.package_info().version.to_string();
        let check = launcher_core::update::check_update(
            &current,
            launcher_core::update::current_platform(),
            &UreqClient,
        )
        .map_err(|e| e.to_string())?;
        if !check.available {
            return Err("УСТАНОВЛЕНА ПОСЛЕДНЯЯ ВЕРСИЯ".to_string());
        }
        let asset = check
            .asset
            .ok_or_else(|| "В РЕЛИЗЕ НЕТ ФАЙЛА ДЛЯ ВАШЕЙ ОС".to_string())?;

        #[cfg(target_os = "linux")]
        let appimage = std::env::var("APPIMAGE")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| {
                "АВТОУСТАНОВКА ДОСТУПНА ТОЛЬКО ДЛЯ APPIMAGE (лаунчер запущен из исходников)"
                    .to_string()
            })?;

        let dir = paths::data_dir().join("updates");
        set_update_progress(true, 0, 0, "СКАЧИВАНИЕ ОБНОВЛЕНИЯ...");
        let downloaded = launcher_core::update::download_asset(&asset, &dir, |done, total| {
            set_update_progress(true, done, total, "СКАЧИВАНИЕ ОБНОВЛЕНИЯ...");
        })
        .map_err(|e| {
            set_update_progress(false, 0, 0, "ОШИБКА ОБНОВЛЕНИЯ");
            e.to_string()
        })?;

        set_update_progress(true, 1, 1, "ПОДГОТОВКА К УСТАНОВКЕ...");

        #[cfg(target_os = "linux")]
        {
            let script = launcher_core::update::write_linux_apply_script(
                &dir,
                std::process::id(),
                &downloaded,
                std::path::Path::new(&appimage),
            )
            .map_err(|e| e.to_string())?;
            Command::new("/bin/sh")
                .arg(&script)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("скрипт обновления: {e}"))?;
        }

        #[cfg(target_os = "windows")]
        {
            Command::new(&downloaded)
                .arg("/S")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("установщик обновления: {e}"))?;
        }

        set_update_progress(true, 1, 1, "ПЕРЕЗАПУСК ЛАУНЧЕРА...");
        let app_exit = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            app_exit.exit(0);
        });
        Ok("ОБНОВЛЕНИЕ УСТАНОВЛЕНО. ЛАУНЧЕР ПЕРЕЗАПУСКАЕТСЯ.".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Опрос прогресса скачивания обновления из UI.
#[tauri::command]
fn update_progress() -> UpdateProgress {
    UPDATE_PROGRESS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

#[tauri::command]
async fn overlay_poll() -> Result<OverlayPoll, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let cfg = Config::load(&paths::config_path()).unwrap_or_default();
        OverlayPoll {
            config: cfg.overlay.normalized(),
            metrics: launcher_core::overlay::collect(),
            accent: cfg.ui.accent.clone(),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Горячая клавиша/кнопка: переключить оверлей. Возвращает новое состояние visible.
#[tauri::command]
fn overlay_toggle(app: AppHandle) -> Result<bool, String> {
    toggle_overlay_quick(&app)
}

/// Цифры для превью в настройках (без окна оверлея).
#[tauri::command]
async fn overlay_metrics() -> Result<launcher_core::overlay::OverlayMetrics, String> {
    tauri::async_runtime::spawn_blocking(launcher_core::overlay::collect)
        .await
        .map_err(|e| e.to_string())
}

/// Регистрация действия в KDE KGlobalAccel (D-Bus): компонент 812glauncher, действие toggle_overlay,
/// горячая клавиша Shift+Num+8 (код Qt 570425400). Если пользователь уже назначил свою — не трогаем.
#[cfg(target_os = "linux")]
fn register_kglobalaccel_hotkey() {
    let action = "['812glauncher','toggle_overlay','812GLauncher','Показать или скрыть оверлей']";
    let call = |method: &str, args: &[&str]| -> Option<String> {
        let mut cmd = std::process::Command::new("gdbus");
        cmd.args(["call", "--session", "--dest", "org.kde.kglobalaccel", "--object-path", "/kglobalaccel", "--method", method]);
        cmd.args(args);
        let out = cmd.output().ok()?;
        if out.status.success() {
            Some(String::from_utf8_lossy(&out.stdout).to_string())
        } else {
            None
        }
    };
    if call("org.kde.KGlobalAccel.doRegister", &[action]).is_none() {
        return; // нет KDE / KGlobalAccel — горячая клавиша недоступна
    }
    let keys = call("org.kde.KGlobalAccel.shortcutKeys", &[action]).unwrap_or_default();
    // Без флага SetPresent (2) KGlobalAccel считает действие отсутствующим (isActive=false)
    // и не перехватывает реальное нажатие клавиш (invokeShortcut при этом работает).
    // Если клавиша уже назначена (в т.ч. пользователем), оставляем её и лишь активируем действие.
    let keys_gv = if keys.contains("570425400") {
        if let (Some(a), Some(b)) = (keys.find('['), keys.rfind(']')) {
            keys[a..=b].to_string()
        } else {
            "[([570425400],)]".to_string()
        }
    } else {
        "[([570425400],)]".to_string()
    };
    let _ = call("org.kde.KGlobalAccel.setShortcutKeys", &[action, &keys_gv, "2"]);
}

/// Слушает сигнал KGlobalAccel о нажатии Shift+Num 8 и переключает оверлей.
#[cfg(target_os = "linux")]
fn spawn_overlay_hotkey_listener(app: AppHandle) {
    // Подчищаем осиротевший dbus-monitor от прошлого запуска (если процесс убили сигналом).
    let _ = std::process::Command::new("pkill")
        .args(["-f", "dbus-monitor --session type='signal',interface='org.kde.kglobalaccel.Component',member='globalShortcutPressed',path='/component/812glauncher'"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    std::thread::spawn(move || loop {
        use std::io::{BufRead, BufReader};
        use std::process::Stdio;
        let monitor = std::process::Command::new("dbus-monitor")
            .args([
                "--session",
                "type='signal',interface='org.kde.kglobalaccel.Component',member='globalShortcutPressed',path='/component/812glauncher'",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = monitor else {
            eprintln!("[overlay] dbus-monitor не запущен: горячая клавиша недоступна");
            return;
        };
        OVERLAY_MONITOR_PID.store(child.id(), std::sync::atomic::Ordering::Relaxed);
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            let mut armed = false;
            for line in reader.lines().map_while(Result::ok) {
                if line.contains("member=globalShortcutPressed") {
                    armed = true;
                    continue;
                }
                if armed && line.contains("string \"toggle_overlay\"") {
                    armed = false;
                    let _ = toggle_overlay_quick(&app);
                } else if armed && line.contains("string \"") && !line.contains("\"812glauncher\"") {
                    armed = false;
                }
            }
        }
        let _ = child.wait();
        std::thread::sleep(Duration::from_secs(3));
    });
}

/// PID запущенного dbus-monitor (горячая клавиша), чтобы погасить его при выходе из лаунчера.
#[cfg(target_os = "linux")]
static OVERLAY_MONITOR_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(not(target_os = "linux"))]
fn register_kglobalaccel_hotkey() {}

/// Глобальная горячая клавиша Shift+Num 8 на Windows: Win32 RegisterHotKey в отдельном потоке
/// с собственным циклом сообщений. Нажатие переключает оверлей через главный поток Tauri.
#[cfg(target_os = "windows")]
mod win_hotkey {
    use super::*;
    use std::ffi::c_void;

    #[repr(C)]
    struct WinPoint {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    struct WinMsg {
        hwnd: *mut c_void,
        message: u32,
        wParam: usize,
        lParam: isize,
        time: u32,
        pt: WinPoint,
        lPrivate: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterHotKey(hWnd: *mut c_void, id: i32, fsModifiers: u32, vk: u32) -> i32;
        fn GetMessageW(lpMsg: *mut WinMsg, hWnd: *mut c_void, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
    }

    const HOTKEY_ID: i32 = 0x8128;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_NOREPEAT: u32 = 0x4000;
    const VK_NUMPAD8: u32 = 0x68;
    const WM_HOTKEY: u32 = 0x0312;

    pub fn spawn(app: AppHandle) {
        std::thread::spawn(move || {
            let ok = unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, MOD_SHIFT | MOD_NOREPEAT, VK_NUMPAD8) };
            if ok == 0 {
                eprintln!("[overlay] RegisterHotKey(Shift+Num 8) не удался: клавиша занята другой программой");
                return;
            }
            loop {
                let mut msg: WinMsg = unsafe { std::mem::zeroed() };
                let r = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
                if r <= 0 {
                    break;
                }
                if msg.message == WM_HOTKEY && msg.wParam == HOTKEY_ID as usize {
                    let app_main = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let _ = toggle_overlay_quick(&app_main);
                    });
                }
            }
        });
    }
}

#[cfg(target_os = "windows")]
fn spawn_overlay_hotkey_listener(app: AppHandle) {
    win_hotkey::spawn(app);
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn spawn_overlay_hotkey_listener(_app: AppHandle) {}

/// Фоновый цикл видимости оверлея (раз в 700 мс).
fn spawn_overlay_visibility_loop(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(700));
        refresh_overlay_window(&app);
    });
}

/// Исключает окно лаунчера/оверлея (класс 812glauncher) из эффекта Liquid Glass
/// (Blacklist-режим BlurNonMatching): иначе прозрачное полноэкранное окно оверлея
/// заставляет эффект размывать всю игру за ним. Правит только kwinrc, если эффект установлен,
/// и перечитывает настройки эффекта через D-Bus KWin. Тихий no-op без KDE.
#[cfg(target_os = "linux")]
fn ensure_liquidglass_exclusion() {
    let home = std::env::var("HOME").unwrap_or_default();
    let rc = std::path::PathBuf::from(&home).join(".config/kwinrc");
    let Ok(text) = std::fs::read_to_string(&rc) else { return };
    if !text.contains("[Effect-liquidglass]") {
        return;
    }
    let cur = std::process::Command::new("kreadconfig6")
        .args(["--file", "kwinrc", "--group", "Effect-liquidglass", "--key", "WindowClasses"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let has = cur.lines().any(|l| l.trim() == "812glauncher");
    if !has {
        let new_val = if cur.is_empty() { "812glauncher".to_string() } else { format!("{cur}\n812glauncher") };
        let _ = std::process::Command::new("kwriteconfig6")
            .args(["--file", "kwinrc", "--group", "Effect-liquidglass", "--key", "WindowClasses", &new_val])
            .status();
    }
    // Перечитать конфиг эффекта, чтобы правило применилось без перезапуска KWin.
    let _ = std::process::Command::new("qdbus6")
        .args(["org.kde.KWin", "/Effects", "org.kde.kwin.Effects.reconfigureEffect", "liquidglass"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(not(target_os = "linux"))]
fn ensure_liquidglass_exclusion() {}

/// Правило KWin: окно оверлея (класс 812glauncher, заголовок «812GLauncher Overlay») принудительно
/// кладётся в слой CriticalNotificationLayer (7) — выше активного полноэкранного окна (5).
/// Без этого на Wayland полноэкранная игра перекрывает оверлей (always_on_top там не работает).
#[cfg(target_os = "linux")]
fn ensure_kwin_overlay_layer_rule() {
    let home = std::env::var("HOME").unwrap_or_default();
    let rc = std::path::PathBuf::from(&home).join(".config/kwinrulesrc");
    let text = std::fs::read_to_string(&rc).unwrap_or_default();
    let marker = "Description=812GLauncher Overlay above fullscreen";
    if text.contains(marker) {
        return;
    }
    // Находим максимальный номер секции [N] и список существующих правил.
    let mut max_id: u32 = 0;
    let mut rules: Vec<String> = Vec::new();
    let mut in_general = false;
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
            in_general = rest == "General";
            if let Ok(n) = rest.parse::<u32>() {
                max_id = max_id.max(n);
            }
        } else if in_general {
            if let Some(v) = t.strip_prefix("rules=") {
                rules = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            }
        }
    }
    let new_id = max_id + 1;
    rules.push(new_id.to_string());
    let rules_value = rules.join(",");
    let count_value = rules.len().to_string();
    // Обновляем/вставляем count и rules в секцию [General].
    let mut out: Vec<String> = Vec::new();
    let mut has_general = false;
    let mut in_g = false;
    let mut wrote_count = false;
    let mut wrote_rules = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if in_g {
                if !wrote_count { out.push(format!("count={count_value}")); }
                if !wrote_rules { out.push(format!("rules={rules_value}")); }
            }
            in_g = t == "[General]";
            if in_g { has_general = true; wrote_count = false; wrote_rules = false; }
            out.push(line.to_string());
            if in_g {
                out.push(format!("count={count_value}"));
                out.push(format!("rules={rules_value}"));
                wrote_count = true;
                wrote_rules = true;
            }
            continue;
        }
        if in_g && (t.starts_with("count=") || t.starts_with("rules=")) {
            continue;
        }
        out.push(line.to_string());
    }
    if in_g {
        if !wrote_count { out.push(format!("count={count_value}")); }
        if !wrote_rules { out.push(format!("rules={rules_value}")); }
    }
    if !has_general {
        out.insert(0, format!("rules={rules_value}"));
        out.insert(0, format!("count={count_value}"));
        out.insert(0, "[General]".to_string());
    }
    let rule = format!(
        "\n[{new_id}]\n{marker}\nlayer=7\nlayerrule=2\ntitle=812GLauncher Overlay\ntitlematch=1\nwmclass=812glauncher\nwmclassmatch=1\nwmclasscomplete=false\n"
    );
    let mut content = out.join("\n");
    content.push_str(&rule);
    if let Some(parent) = rc.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&rc, content);
    let _ = std::process::Command::new("qdbus6")
        .args(["org.kde.KWin", "/KWin", "org.kde.KWin.reconfigure"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(not(target_os = "linux"))]
fn ensure_kwin_overlay_layer_rule() {}

/// Создаёт окно оверлея (один раз при старте) и запускает его службы.
fn setup_overlay(app: &tauri::App) {
    ensure_liquidglass_exclusion();
    ensure_kwin_overlay_layer_rule();
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    let win = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("812GLauncher Overlay")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .shadow(false)
        .fullscreen(true)
        .visible(false)
        .build();
    match win {
        Ok(_w) => { /* клики отключаются после первого показа (см. refresh_overlay_window) */ }
        Err(e) => eprintln!("[overlay] окно не создано: {e}"),
    }
    let handle = app.handle().clone();
    register_kglobalaccel_hotkey();
    spawn_overlay_hotkey_listener(handle.clone());
    spawn_overlay_visibility_loop(handle);
}

/// Добавляет в запускаемую команду окружение MangoHud (лог FPS для оверлея).
fn apply_mangohud_env(cmd: &mut Command) {
    for (k, v) in launcher_core::overlay::mangohud_env_vars() {
        cmd.env(k, v);
    }
}

/// Свободное место на диске для папки (байты). Unix: df -Pk; если папки ещё нет — берём родителя.
fn free_disk_bytes(dir: &std::path::Path) -> u64 {
    #[cfg(unix)]
    {
        let mut cur = dir.to_path_buf();
        while !cur.exists() {
            if !cur.pop() {
                break;
            }
        }
        let target = if cur.as_os_str().is_empty() { std::path::PathBuf::from("/") } else { cur };
        let out = std::process::Command::new("df")
            .args(["-Pk", &target.to_string_lossy()])
            .output();
        if let Ok(out) = out {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().nth(1) {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() >= 4 {
                    if let Ok(kb) = cols[3].parse::<u64>() {
                        return kb * 1024;
                    }
                }
            }
        }
        0
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        0
    }
}

/// Системная информация для окна «О моей системе» (локально, без сети).
/// На Windows сбор идёт через PowerShell/WMI, поэтому выполняем в фоновом потоке.
#[tauri::command]
async fn system_info() -> Result<launcher_core::sysinfo::SystemInfo, String> {
    tauri::async_runtime::spawn_blocking(launcher_core::sysinfo::collect)
        .await
        .map_err(|e| e.to_string())
}

/// Копирование текста в системный буфер обмена (кнопка «СКОПИРОВАТЬ» в окне «О моей системе»).
/// Linux: wl-copy / xclip / xsel, запасной путь — KDE Klipper через qdbus6.
#[tauri::command]
fn copy_to_clipboard(text: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        use std::io::Write;
        let candidates: [(&str, &[&str]); 3] = [
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ];
        for (prog, args) in candidates {
            if let Ok(mut child) = std::process::Command::new(prog)
                .args(args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    return Ok(());
                }
            }
        }
        if let Ok(out) = std::process::Command::new("qdbus6")
            .args([
                "org.kde.klipper",
                "/klipper",
                "org.kde.klipper.klipper.setClipboardContents",
                &text,
            ])
            .output()
        {
            if out.status.success() {
                return Ok(());
            }
        }
        Err("не удалось скопировать в буфер обмена".into())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = text;
        Err("копирование в буфер обмена на этой системе не поддерживается".into())
    }
}

#[tauri::command]
fn disk_free(path: Option<String>) -> u64 {
    let dir = match path {
        Some(p) if !p.trim().is_empty() => std::path::PathBuf::from(p),
        _ => std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(".")),
    };
    free_disk_bytes(&dir)
}

/// Автозакрытие Battle.net после выхода из игры (опция [battlenet] auto_close_after_game):
/// ждём появления процесса игры в /proc, затем его исчезновения, и закрываем Battle.net (wineserver -k).
#[cfg(unix)]
fn spawn_battlenet_autoclose(cfg: Config, game: launcher_core::Game) {
    use std::time::{Duration, Instant};
    let names: Vec<String> = match launcher_core::battlenet_launcher::find_game_exe(&cfg, &game) {
        Some(p) => p
            .file_name()
            .map(|n| vec![n.to_string_lossy().to_ascii_lowercase()])
            .unwrap_or_default(),
        None => {
            let code = launcher_core::providers::battlenet::product_code_of(&game);
            launcher_core::battlenet_launcher::exe_names_for_code(&code)
        }
    };
    if names.is_empty() {
        return;
    }
    let exe_dir = launcher_core::battlenet_launcher::find_game_exe(&cfg, &game)
        .and_then(|p| p.parent().map(|d| d.to_string_lossy().to_ascii_lowercase()));
    std::thread::spawn(move || {
        let running = || -> bool {
            let Ok(rd) = std::fs::read_dir("/proc") else { return false };
            for e in rd.flatten() {
                let pid_ok = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()).is_some();
                if !pid_ok {
                    continue;
                }
                if let Ok(cmd) = std::fs::read(e.path().join("cmdline")) {
                    if cmd.is_empty() {
                        continue;
                    }
                    let low = String::from_utf8_lossy(&cmd).to_ascii_lowercase();
                    // Путь exe игры (например z:\...\_forever_\wow.exe) или имя exe из списка.
                    if let Some(dir) = &exe_dir {
                        if low.contains(dir) && names.iter().any(|n| low.contains(n)) {
                            return true;
                        }
                    } else if names.iter().any(|n| low.contains(n)) {
                        return true;
                    }
                }
            }
            false
        };
        // Ждём появления процесса игры (до 15 минут).
        let started = Instant::now();
        let mut appeared = false;
        while started.elapsed() < Duration::from_secs(15 * 60) {
            if running() {
                appeared = true;
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        if !appeared {
            return;
        }
        // Ждём выхода из игры.
        let game_start = Instant::now();
        while game_start.elapsed() < Duration::from_secs(24 * 3600) {
            std::thread::sleep(Duration::from_secs(3));
            if !running() {
                break;
            }
        }
        // Небольшая задержка (сохранения/синхронизация) и закрываем Battle.net.
        std::thread::sleep(Duration::from_secs(4));
        let _ = launcher_core::battlenet_launcher::stop_battlenet(&cfg);
    });
}

#[cfg(not(unix))]
fn spawn_battlenet_autoclose(_cfg: Config, _game: launcher_core::Game) {}

/* ---------------------------- установка: пауза / отмена / проверка / удаление ---------------------------- */

#[tauri::command]
async fn install_pause(store: String, id: String) -> Result<(), String> {
    let k = launcher_core::installs::key(&store, &id);
    tauri::async_runtime::spawn_blocking(move || launcher_core::installs::pause(&k).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_resume(store: String, id: String) -> Result<(), String> {
    let k = launcher_core::installs::key(&store, &id);
    tauri::async_runtime::spawn_blocking(move || launcher_core::installs::resume(&k).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_cancel(store: String, id: String) -> Result<(), String> {
    let k = launcher_core::installs::key(&store, &id);
    tauri::async_runtime::spawn_blocking(move || launcher_core::installs::cancel(&k).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct TaskOutcome {
    note: String,
}

fn legendary_bin(cfg: &Config) -> Result<std::path::PathBuf, String> {
    launcher_core::bootstrap::legendary_path(cfg).ok_or_else(|| "движок legendary не найден (установите любую игру Epic)".to_string())
}

/// Проверка целостности файлов (Epic: legendary verify). Прогресс идёт в installs.json (kind = verify).
#[tauri::command]
async fn verify_game(store: String, id: String) -> Result<TaskOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<TaskOutcome, String> {
        if store != "epic" {
            return Err("Проверка файлов пока поддерживается только для Epic Games".into());
        }
        let cfg = load_config_and_refresh();
        let legendary = legendary_bin(&cfg)?;
        let launcher = build_launcher();
        let store_e = Store::parse(&store).ok_or_else(|| "неизвестный магазин".to_string())?;
        let title = launcher
            .game(store_e, &id)
            .map(|g| g.title)
            .unwrap_or_else(|_| id.clone());
        launcher_core::installs::spawn_task(
            "epic",
            &id,
            &title,
            "verify",
            &legendary.to_string_lossy(),
            vec!["verify".into(), id.clone()],
            0.0,
        )
        .map_err(|e| e.to_string())?;
        Ok(TaskOutcome { note: format!("Проверка файлов запущена: {title}") })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Удаление игры: Epic — legendary uninstall --yes --skip-uninstaller; Steam — steam://uninstall/<appid>;
/// Battle.net — через клиент Battle.net.
#[tauri::command]
async fn uninstall_game(store: String, id: String) -> Result<TaskOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<TaskOutcome, String> {
        let cfg = load_config_and_refresh();
        let launcher = build_launcher();
        let store_s = Store::parse(&store).ok_or_else(|| "неизвестный магазин".to_string())?;
        let title = launcher
            .game(store_s, &id)
            .map(|g| g.title)
            .unwrap_or_else(|_| id.clone());
        match store_s {
            Store::Epic => {
                let legendary = legendary_bin(&cfg)?;
                launcher_core::installs::spawn_task(
                    "epic",
                    &id,
                    &title,
                    "uninstall",
                    &legendary.to_string_lossy(),
                    // --yes обязателен: без него legendary спрашивает подтверждение в stdin
                    // (у нас stdin = /dev/null) и падает с EOFError: EOF when reading a line.
                    vec!["uninstall".into(), "--yes".into(), "--skip-uninstaller".into(), id.clone()],
                    0.0,
                )
                .map_err(|e| e.to_string())?;
                Ok(TaskOutcome { note: format!("Удаление запущено: {title}") })
            }
            Store::Steam => {
                execute(&Action::OpenUrl { url: format!("steam://uninstall/{id}") })?;
                Ok(TaskOutcome { note: format!("Удаление через Steam: {title}") })
            }
            Store::Battlenet => Err("Игры Battle.net удаляются через клиент Battle.net (кнопка «ОТКРЫТЬ BATTLE.NET»)".into()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Детали игры (Steam: описание, дата выхода, разработчик, издатель, жанры + оценка ProtonDB).
#[tauri::command]
async fn game_details(store: String, id: String) -> Result<launcher_core::details::GameDetails, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<launcher_core::details::GameDetails, String> {
        let key = format!("{store}:{id}");
        if let Some(d) = launcher_core::details::get_cached(&key) {
            return Ok(d);
        }
        if store == "steam" {
            let d = launcher_core::details::steam_details(&UreqClient, &id, "russian").map_err(|e| e.to_string())?;
            launcher_core::details::put_cached(&key, &d);
            return Ok(d);
        }
        Ok(launcher_core::details::GameDetails::default())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn run_action(
    kind: &str,
    store: &str,
    id: &str,
    components: Option<Vec<String>>,
    languages: Option<Vec<String>>,
) -> Result<ActionOutcome, String> {
    let store = Store::parse(store).ok_or_else(|| format!("неизвестный магазин: {store}"))?;
    let launcher = build_launcher();

    // Проверка окружения как у Steam: всё ли есть на компьютере, докачать недостающее.
    let pf_kind = if kind == "launch_direct" { "launch" } else { kind };
    let checks = launcher_core::bootstrap::preflight(store, pf_kind, &launcher.config, &UreqClient);
    if let Some(err) = launcher_core::bootstrap::failures_text(&checks) {
        return Err(format!("Не готово: {err}"));
    }

    let action = if kind == "install" {
        match (store, components.as_deref()) {
            // Epic с выбором компонентов (или без SDL: ядро само подставит --skip-sdl)
            (Store::Epic, Some(_)) => launcher_core::providers::epic::epic_install_action(
                &launcher.config,
                id,
                components.as_deref(),
                languages.as_deref(),
            ),
            _ => launcher.install(store, id).map_err(|e| e.to_string())?,
        }
    } else if kind == "launch_direct" {
        launcher.launch_direct(store, id).map_err(|e| e.to_string())?
    } else {
        launcher.launch(store, id).map_err(|e| e.to_string())?
    };

    // Steam-игры: по умолчанию не показывать окно Steam. Если клиент не запущен, поднимаем
    // его скрыто (`steam -silent`) ДО перехода по steam://run/<appid>, чтобы окно не открылось.
    let mut steam_bg_note = String::new();
    if kind == "launch" && store == Store::Steam && launcher.config.steam.launch_silent {
        match ensure_steam_silent() {
            Ok(true) => steam_bg_note = " (Steam поднят в фоне)".to_string(),
            Ok(false) => {}
            Err(e) => eprintln!("[steam -silent] {e}; запускаю обычным способом"),
        }
    }

    // Установка Epic: legendary запускается с перехватом вывода, прогресс пишется в installs.json
    // (UI опрашивает install_states и показывает «УСТАНОВКА N%» / текст ошибки).
    let mut monitored = false;
    if kind == "install" && store == Store::Epic {
        if let Action::Run { program, args } = &action {
            let title = launcher
                .game(store, id)
                .map(|g| g.title)
                .unwrap_or_else(|_| id.to_string());
            launcher_core::installs::spawn_install(
                store.id(),
                id,
                &title,
                program,
                args.clone(),
                launcher.config.downloads.speed_limit_mbps,
            )
            .map_err(|e| e.to_string())?;
            monitored = true;
        }
    }
    #[cfg(target_os = "windows")]
    if kind == "launch" || kind == "launch_direct" {
        presentmon::ensure_started();
    }
    if !monitored {
        execute(&action)?;
    }

    // Battle.net: опция «закрывать Battle.net после выхода из игры».
    if kind == "launch" && store == Store::Battlenet && launcher.config.battlenet.auto_close_after_game {
        if let Ok(g) = launcher.game(store, id) {
            spawn_battlenet_autoclose(launcher.config.clone(), g);
        }
    }

    // Учёт игрового времени: при запуске открываем сессию, фоновый монитор её закроет.
    if kind == "launch" || kind == "launch_direct" {
        if let Ok(g) = launcher.game(store, id) {
            let key = format!("{}:{}", store.id(), g.id);
            let keyword = launcher_core::playtime::keyword_for(g.install_path.as_deref(), &g.title);
            let _ = launcher_core::playtime::session_start(&key, &keyword, launcher_core::playtime::now_epoch());
        }
    }

    let note = if monitored {
        format!("Установка запущена: {id}")
    } else {
        match &action {
            Action::OpenUrl { url } => format!("Открыто: {url}{steam_bg_note}"),
            Action::Run { program, args } => format!("Запущено: {program} {}{steam_bg_note}", args.join(" ")),
            Action::Manual { instructions, .. } => instructions.clone(),
        }
    };
    Ok(ActionOutcome { action, executed: true, note })
}

/// Выполняет действие, которое вернуло ядро.
fn execute(action: &Action) -> Result<(), String> {
    match action {
        Action::OpenUrl { url } => open_url(url),
        Action::Run { program, args } => {
            let mut cmd = Command::new(program);
            cmd.args(args);
            apply_mangohud_env(&mut cmd);
            cmd.spawn()
                .map(|_| ())
                .map_err(|e| format!("не удалось запустить {program}: {e}"))
        }
        Action::Manual { url, .. } => match url {
            Some(u) => open_url(u),
            None => Ok(()),
        },
    }
}

/// Открывает URL (steam://, battlenet://, страницу входа) системным обработчиком.
fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("не удалось открыть {url}: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("не удалось открыть {url}: {e}"))
    }
}

/// Раскладывает встроенные ресурсы (legendary, MangoHud) для работы «из коробки».
fn setup_bundled_assets(app: &tauri::App) {
    use tauri::Manager;
    if let Ok(res) = app.path().resource_dir() {
        let _ = launcher_core::bundled::install_bundled_legendary(&res);
        let _ = launcher_core::bundled::install_bundled_mangohud(&res);
        #[cfg(target_os = "windows")]
        let _ = launcher_core::bundled::install_bundled_presentmon(&res);
    }
}

/// FPS-трекер на Windows: PresentMon (встроен в ресурсы) читает ETW-события Present()
/// всех процессов, пишет CSV в stdout; поток разбирает строки и складывает FPS по процессам,
/// оверлей берёт значение для активного (foreground) окна.
#[cfg(target_os = "windows")]
mod presentmon {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::sync::Mutex;

    static CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);

    pub fn ensure_started() {
        let mut guard = CHILD.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(child) = guard.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                return; // уже работает
            }
        }
        let exe = launcher_core::bundled::presentmon_exe_path();
        if !exe.is_file() {
            eprintln!("[presentmon] не найден встроенный PresentMon: {}", exe.display());
            return;
        }
        launcher_core::overlay::windows_present_reset();
        use std::os::windows::process::CommandExt;
        let spawned = Command::new(&exe)
            .args([
                "--output_stdout",
                "--no_console_stats",
                "--session_name",
                "812GLauncher",
                "--stop_existing_session",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn();
        match spawned {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    std::thread::spawn(move || {
                        let reader = BufReader::new(stdout);
                        let mut cols: Option<(usize, usize)> = None;
                        for line in reader.lines().map_while(Result::ok) {
                            if cols.is_none() {
                                cols = launcher_core::overlay::parse_presentmon_header(&line);
                                continue;
                            }
                            if let Some((a, m)) = cols {
                                if let Some((app, fps)) =
                                    launcher_core::overlay::parse_presentmon_row(&line, a, m)
                                {
                                    launcher_core::overlay::windows_present_report(&app, fps);
                                }
                            }
                        }
                    });
                }
                *guard = Some(child);
            }
            Err(e) => eprintln!("[presentmon] не удалось запустить {}: {e}", exe.display()),
        }
    }

    pub fn stop() {
        if let Some(mut child) = CHILD.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn main() {
    // Фоновый монитор учёта игрового времени: раз в 15 секунд закрывает завершённые сессии.
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(15));
        launcher_core::playtime::tick_now();
    });

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            statuses,
            library,
            proton_tools,
            steam_login,
            steam_logout,
            epic_login_begin,
            epic_login_finish,
            epic_logout,
            open_link,
            pick_folder,
            profiles_list,
            profile_register,
            profile_switch,
            profile_logout,
            install_states,
            game_requirements,
            epic_components,
            steam_store_login,
            battlenet_login,
            install_game,
            launch_game,
            launch_direct,
            battlenet_launcher_status,
            battlenet_install,
            battlenet_open,
            battlenet_stop,
            install_pause,
            install_resume,
            install_cancel,
            verify_game,
            uninstall_game,
            game_details,
            system_info,
            copy_to_clipboard,
            disk_free,
            overlay_poll,
            overlay_toggle,
            overlay_metrics,
            app_version,
            startup_begin,
            startup_status,
            check_update,
            install_update,
            update_progress
        ])
        .setup(|app| {
            setup_bundled_assets(app);
            setup_overlay(app);
            setup_splash(app);
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    use tauri::Manager;
                    if let Some(ov) = window.app_handle().get_webview_window("overlay") {
                        let _ = ov.close();
                    }
                    if let Some(sp) = window.app_handle().get_webview_window("splash") {
                        let _ = sp.close();
                    }
                    window.app_handle().exit(0);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("ошибка сборки 812GLauncher")
        .run(|_app, event| {
            if matches!(event, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
                #[cfg(target_os = "linux")]
                {
                    let pid = OVERLAY_MONITOR_PID.load(std::sync::atomic::Ordering::Relaxed);
                    if pid > 0 {
                        let _ = Command::new("kill").arg(pid.to_string()).status();
                    }
                }
                #[cfg(target_os = "windows")]
                presentmon::stop();
            }
        });
}
