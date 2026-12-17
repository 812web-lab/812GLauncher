//! glctl: консольная проверка ядра без GUI.
//! glctl status | library | protons | sysinfo | overlay | steam-login | epic-login <code> | install <store> <id> | launch <store> <id> | init-config
//! Глобальный флаг --config <path> задаёт файл конфига.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use launcher_core::auth;
use launcher_core::config::Config;
use launcher_core::net::UreqClient;
use launcher_core::registry::Launcher;
use launcher_core::Store;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut config_path: PathBuf = launcher_core::paths::config_path();
    let mut rest: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--config" {
            if let Some(p) = args.get(i + 1) {
                config_path = PathBuf::from(p);
                i += 2;
                continue;
            }
            eprintln!("--config требует путь");
            return ExitCode::from(2);
        }
        rest.push(args[i].clone());
        i += 1;
    }

    let cmd = rest.first().map(|s| s.as_str()).unwrap_or("status");
    let mut config = match Config::load(&config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("конфиг: {e}");
            return ExitCode::from(1);
        }
    };

    if cmd == "init-config" {
        return match config.save(&config_path) {
            Ok(()) => {
                println!("Конфиг создан: {}", config_path.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        };
    }

    // Системная информация (окно «О моей системе») без GUI.
    if cmd == "sysinfo" {
        return json_out(&serde_json::to_value(launcher_core::sysinfo::collect()).unwrap());
    }

    // Метрики оверлея (FPS, ЦП, ОЗУ, ГП, VRAM, температуры) без GUI.
    if cmd == "overlay" {
        // Первый вызов CPU% без дельты; второй через 0.3 с даёт загрузку.
        let _ = launcher_core::overlay::collect();
        std::thread::sleep(Duration::from_millis(300));
        return json_out(&serde_json::to_value(launcher_core::overlay::collect()).unwrap());
    }

    let http = Arc::new(UreqClient);

    // Вход через Steam: браузер + локальный callback, затем сохраняем SteamID и ник.
    if cmd == "steam-login" {
        match auth::steam_login(http.as_ref(), open_in_browser, Duration::from_secs(180)) {
            Ok(steam_id) => {
                let name = auth::steam_persona(http.as_ref(), &steam_id).unwrap_or_default();
                config.steam.steam_id = steam_id.clone();
                config.steam.steam_name = name.clone();
                if let Err(e) = config.save(&config_path) {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
                return json_out(&serde_json::json!({ "steam_id": steam_id, "steam_name": name }));
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(1);
            }
        }
    }

    // Вход через Epic: обмен кода авторизации на токены + запись сессии для legendary.
    if cmd == "epic-login" {
        let Some(code) = rest.get(1) else {
            eprintln!("использование: glctl epic-login <authorizationCode>");
            return ExitCode::from(2);
        };
        match auth::epic_exchange_code(http.as_ref(), code) {
            Ok(tokens) => {
                auth::apply_epic_tokens(&mut config.epic, tokens);
                if let Err(e) = config.save(&config_path) {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
                let legendary_path = auth::write_legendary_session(&config.epic).ok();
                return json_out(&serde_json::json!({
                    "account_id": config.epic.account_id,
                    "display_name": config.epic.display_name,
                    "legendary_user_json": legendary_path.map(|p| p.to_string_lossy().to_string()),
                }));
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(1);
            }
        }
    }

    // Обновляем истёкший access_token Epic, чтобы библиотека собралась.
    if let Ok(true) = auth::epic_refresh_if_needed(http.as_ref(), &mut config.epic) {
        let _ = config.save(&config_path);
    }

    let launcher = Launcher::new(config, http);

    let result = match cmd {
        "status" => json_out(&launcher.statuses()),
        "library" => json_out(&launcher.library()),
        "protons" => json_out(&launcher_core::proton::discover(&launcher.config)),
        "components" => {
            let id = rest.get(1).cloned().unwrap_or_default();
            json_out(&launcher_core::components::refresh_options(&UreqClient, &id))
        }
        "install-args" => {
            // glctl install-args <id> [компонент...] [lang=ru,de | lang=all] [dir=/путь]
            // Без lang=... языки не фильтруются (все, как в SDL по умолчанию);
            // dir=... добавляет --base-path (папка установки из настроек downloads.install_dir).
            let id = rest.get(1).cloned().unwrap_or_default();
            let mut selected: Vec<String> = Vec::new();
            let mut languages: Option<Vec<String>> = None;
            let mut base_path: Option<String> = None;
            for a in rest.iter().skip(2) {
                if let Some(d) = a.strip_prefix("dir=") {
                    base_path = Some(d.to_string());
                } else if let Some(l) = a.strip_prefix("lang=") {
                    let list: Vec<String> = if l == "all" || l.is_empty() {
                        Vec::new()
                    } else {
                        l.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
                    };
                    languages = Some(list);
                } else {
                    selected.push(a.clone());
                }
            }
            json_out(&launcher_core::components::epic_install_args(&id, &selected, languages.as_deref(), base_path.as_deref()))
        }
        "reqs" => {
            let store = rest.get(1).and_then(|s| Store::parse(s));
            let id = rest.get(2).cloned().unwrap_or_default();
            let title = rest.get(3).cloned().unwrap_or_default();
            match store {
                Some(Store::Steam) => match launcher_core::requirements::steam_requirements(&UreqClient, &id, "russian") {
                    Ok(r) => json_out(&r),
                    Err(e) => { eprintln!("{e}"); return ExitCode::from(1); }
                },
                Some(Store::Epic) => match launcher_core::requirements::epic_requirements(&UreqClient, &title) {
                    Ok(r) => json_out(&r),
                    Err(e) => { eprintln!("{e}"); return ExitCode::from(1); }
                },
                _ => { eprintln!("использование: glctl reqs <steam|epic> <id> [название]"); return ExitCode::from(2); }
            }
        }
        "steam-store" => {
            let jar = rest.get(1).cloned().unwrap_or_default();
            if jar.is_empty() {
                eprintln!("использование: glctl steam-store <путь к cookies webkit> [steamid]");
                return ExitCode::from(2);
            }
            let sid = rest
                .get(2)
                .cloned()
                .unwrap_or_else(|| launcher.config.steam.steam_id.trim().to_string());
            let Ok(sid_num) = sid.parse::<u64>() else {
                eprintln!("некорректный steamid");
                return ExitCode::from(2);
            };
            let text = match std::fs::read_to_string(&jar) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("cookie-файл: {e}");
                    return ExitCode::from(1);
                }
            };
            let header = launcher_core::steam_store::cookie_header_from_netscape(&text, "store.steampowered.com");
            if !launcher_core::steam_store::has_steam_session(&header) {
                eprintln!("в cookie-файле нет steamLoginSecure для store.steampowered.com");
                return ExitCode::from(1);
            }
            match launcher_core::steam_store::fetch_owned_games(&UreqClient, sid_num, &header)
                .and_then(|games| {
                    let n = games.len();
                    launcher_core::steam_store::save_cache(&sid, &games)?;
                    Ok(n)
                }) {
                Ok(n) => json_out(&serde_json::json!({ "games": n, "saved": true })),
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
            }
        }
        "preflight" => {
            let store = rest.get(1).and_then(|s| Store::parse(s));
            let action = rest.get(2).map(|s| s.as_str()).unwrap_or("install");
            match store {
                Some(store) => json_out(&launcher_core::bootstrap::preflight(store, action, &launcher.config, &UreqClient)),
                None => {
                    eprintln!("использование: glctl preflight <steam|epic|battlenet> <install|launch>");
                    return ExitCode::from(2);
                }
            }
        }
        "bnet-status" => {
            let c = &launcher.config;
            let exe = launcher_core::battlenet_launcher::find_launcher_exe(c);
            json_out(&serde_json::json!({
                "installed": exe.is_some(),
                "exe": exe.map(|p| p.display().to_string()),
                "bnet_exe": launcher_core::battlenet_launcher::find_battlenet_exe(c).map(|p| p.display().to_string()),
                "bnet_dir": launcher_core::battlenet_launcher::bnet_dir(c).display().to_string(),
                "prefix": launcher_core::battlenet_launcher::prefix_dir(c).display().to_string(),
                "proton_used": launcher_core::battlenet_launcher::proton_used_name(c),
                "db_path": launcher_core::providers::battlenet::BattlenetProvider::db_path(c).map(|p| p.display().to_string()),
            }))
        }
        "install" | "launch" | "launch-direct" => {
            let store = rest.get(1).and_then(|s| Store::parse(s));
            let id = rest.get(2).map(|s| s.as_str());
            match (store, id) {
                (Some(store), Some(id)) => {
                    let r = match cmd {
                        "install" => launcher.install(store, id),
                        "launch-direct" => launcher.launch_direct(store, id),
                        _ => launcher.launch(store, id),
                    };
                    match r {
                        Ok(a) => json_out(&a),
                        Err(e) => {
                            eprintln!("{e}");
                            return ExitCode::from(1);
                        }
                    }
                }
                _ => {
                    eprintln!("использование: glctl {cmd} <steam|epic|battlenet> <id>");
                    return ExitCode::from(2);
                }
            }
        }
        other => {
            eprintln!("неизвестная команда: {other}");
            return ExitCode::from(2);
        }
    };
    result
}

fn open_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(not(target_os = "windows"))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn json_out<T: serde::Serialize>(value: &T) -> ExitCode {
    match serde_json::to_string_pretty(value) {
        Ok(s) => {
            println!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
