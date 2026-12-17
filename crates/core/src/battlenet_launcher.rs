//! Battle.net без Steam: собственный Wine-префикс под выбранным Proton.
//!
//! Скачиваем официальный установщик Battle.net в папку установок игр (та же, что для Epic:
//! downloads.install_dir, пусто = ~/Games) в подпапку `Battle.net/`, ставим его в
//! `Battle.net/pfx` под Proton из настроек. Дальше:
//!   - `launch_game_via_battlenet_action` — запуск Battle.net с `--exec=launch <код>`
//!     (клиент сам скачивает/обновляет игру и запускает её);
//!   - `launch_direct_action` — прямой запуск exe игры (Wow.exe и т.п.) в том же
//!     префиксе, без Battle.net и без Steam: экономия 5-6 ГБ оперативной памяти.
//!
//! На Windows все действия — обычный запуск exe без Wine.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::Config;
use crate::error::CoreError;
use crate::model::{Action, Game};
use crate::net::HttpClient;
use crate::proton;

/// Официальная ссылка на установщик Battle.net для Windows (как у Lutris/Bottles/Battle.net).
pub const INSTALLER_URL: &str =
    "https://www.battle.net/download/getInstallerForGame?os=win&version=LIVE&gameProgram=BATTLENET_APP";

/// Имя установщика в папке `Battle.net/`.
pub const INSTALLER_NAME: &str = "Battle.net-Setup.exe";

/// Базовая папка установок: downloads.install_dir (для Epic), пусто = ~/Games.
pub fn base_dir(cfg: &Config) -> PathBuf {
    let explicit = cfg.downloads.install_dir.trim();
    if !explicit.is_empty() {
        PathBuf::from(explicit)
    } else {
        crate::paths::home_dir().join("Games")
    }
}

/// Папка Battle.net (установщик и префикс): `<база>/Battle.net`.
pub fn bnet_dir(cfg: &Config) -> PathBuf {
    base_dir(cfg).join("Battle.net")
}

/// Wine-префикс Battle.net: `<база>/Battle.net/pfx`.
pub fn prefix_dir(cfg: &Config) -> PathBuf {
    bnet_dir(cfg).join("pfx")
}

/// Куда скачивается установщик: `<база>/Battle.net/Battle.net-Setup.exe`.
pub fn installer_path(cfg: &Config) -> PathBuf {
    bnet_dir(cfg).join(INSTALLER_NAME)
}

/// Скачать свежий официальный установщик Battle.net в `<база>/Battle.net/`.
pub fn download_installer(cfg: &Config, http: &dyn HttpClient) -> Result<PathBuf, CoreError> {
    let p = installer_path(cfg);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = http.get_bytes(INSTALLER_URL)?;
    if bytes.len() < 100_000 {
        return Err(CoreError::new(format!(
            "установщик Battle.net подозрительно маленький ({} байт): возможно, ссылка недоступна из вашего региона",
            bytes.len()
        )));
    }
    if &bytes[0..2] != b"MZ" {
        return Err(CoreError::new("по ссылке пришёл не exe-файл установщика Battle.net"));
    }
    std::fs::write(&p, &bytes)?;
    Ok(p)
}

/// Ищем установленный Battle.net в нашем префиксе.
pub fn find_launcher_exe(cfg: &Config) -> Option<PathBuf> {
    if cfg!(windows) {
        for c in [
            r"C:\Program Files (x86)\Battle.net\Battle.net Launcher.exe",
            r"C:\Program Files (x86)\Battle.net\Battle.net.exe",
        ] {
            let p = PathBuf::from(c);
            if p.is_file() {
                return Some(p);
            }
        }
        return None;
    }
    let pfx = prefix_dir(cfg);
    let candidates = [
        "drive_c/Program Files (x86)/Battle.net/Battle.net Launcher.exe",
        "drive_c/Program Files (x86)/Battle.net/Battle.net.exe",
        "drive_c/Program Files/Battle.net/Battle.net Launcher.exe",
        "drive_c/Program Files/Battle.net/Battle.net.exe",
    ];
    for c in candidates {
        let p = pfx.join(c);
        if p.is_file() {
            return Some(p);
        }
    }
    // Фолбэк: пользователь мог выбрать другой путь установки в C:\ — ищем Battle.net/*Launcher*.exe.
    let dc = pfx.join("drive_c");
    if let Ok(rd) = std::fs::read_dir(&dc) {
        for e in rd.flatten() {
            let dir = e.path().join("Battle.net");
            for name in ["Battle.net Launcher.exe", "Battle.net.exe"] {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Выбор Proton для Battle.net: (скрипт `proton`, имя сборки).
/// Важно: под Proton Experimental (11.0-100, проверено 15.12.2026) окно входа Battle.net
/// остаётся пустым/чёрным; стабильный Proton 11.0 рисует экран входа нормально.
/// Поэтому если в настройках выбран Experimental, а стабильный Proton есть — берём стабильный
/// (с наибольшей версией). Иначе — выбранный в настройках.
pub fn pick_battlenet_proton(cfg: &Config) -> Result<(PathBuf, String), CoreError> {
    let tools = proton::discover(cfg);
    let tool = cfg.proton.tool.trim();
    let mut chosen: Option<(PathBuf, String)> = None;
    if !tool.is_empty() {
        if let Some(t) = tools.iter().find(|t| t.script == tool) {
            chosen = Some((PathBuf::from(&t.script), t.name.clone()));
        } else if PathBuf::from(tool).is_file() {
            chosen = Some((PathBuf::from(tool), "Proton (вручную)".into()));
        }
    }
    let (path, name) = chosen.ok_or_else(|| {
        CoreError::new("Proton не выбран или не найден. Настройки → PROTON (ИЗ STEAM) → выберите сборку")
    })?;
    if name.to_ascii_lowercase().contains("experimental") {
        let mut stable: Vec<(u32, PathBuf, String)> = tools
            .iter()
            .filter_map(|t| {
                let n = t.name.trim();
                let low = n.to_ascii_lowercase();
                if low.contains("experimental") || low.contains("hotfix") {
                    return None;
                }
                let ver = n.strip_prefix("Proton ")?.split('.').next()?.parse::<u32>().ok()?;
                Some((ver, PathBuf::from(&t.script), t.name.clone()))
            })
            .collect();
        stable.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some((_, p, n)) = stable.into_iter().next() {
            return Ok((p, n));
        }
    }
    Ok((path, name))
}

/// Понятная ошибка, когда на Linux выключен переключатель Proton-совместимости Battle.net.
pub fn proton_disabled_error() -> CoreError {
    CoreError::new(
        "Proton-совместимость для Battle.net выключена. Включите переключатель «ИСПОЛЬЗОВАТЬ PROTON-СОВМЕСТИМОСТЬ ДЛЯ BATTLE.NET» в настройках → BATTLE.NET (на Linux Battle.net работает только через Proton; на Windows он работает нативно)",
    )
}

/// На Linux Battle.net требует Proton; на Windows работает нативно и переключатель не нужен.
fn ensure_proton_compat(cfg: &Config) -> Result<(), CoreError> {
    if !cfg!(windows) && !cfg.battlenet.use_proton {
        return Err(proton_disabled_error());
    }
    Ok(())
}

/// Скрипт `proton` для Battle.net (с учётом обхода пустого окна входа в Experimental).
/// Battle.net под голым `wine` из Proton не работает (Agent.exe, 32-битный, не запускается:
/// ошибка BLZBNTBTS0000005C / «не удается запустить Battle.net Update Agent»).
pub fn proton_script(cfg: &Config) -> Result<PathBuf, CoreError> {
    Ok(pick_battlenet_proton(cfg)?.0)
}

/// Имя Proton, которым реально запускается Battle.net (для подписи в настройках).
pub fn proton_used_name(cfg: &Config) -> String {
    pick_battlenet_proton(cfg).map(|(_, n)| n).unwrap_or_default()
}

/// Переменные окружения для `proton run`: STEAM_COMPAT_DATA_PATH = папка, внутри которой `pfx`
/// (для нашего Battle.net это `<база>/Battle.net`), STEAM_COMPAT_CLIENT_INSTALL_PATH = корень Steam
/// (найденный от скрипта proton) и дополнительные переменные.
fn proton_env_args(script: &Path, data_path: &Path, extra_env: &[&str]) -> Vec<String> {
    let steam_root = script
        .ancestors()
        .skip(1)
        .find(|p| p.join("steamapps").is_dir())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| crate::paths::home_dir().join(".steam/steam"));
    let mut args: Vec<String> = vec![
        format!("STEAM_COMPAT_DATA_PATH={}", data_path.display()),
        format!("STEAM_COMPAT_CLIENT_INSTALL_PATH={}", steam_root.display()),
    ];
    for e in extra_env {
        args.push((*e).to_string());
    }
    args.push(script.to_string_lossy().to_string());
    args.push("run".into());
    args
}

/// Запуск exe через `proton run` в префиксе `<data_path>/pfx`.
fn run_via_proton(
    cfg: &Config,
    data_path: &Path,
    exe: &Path,
    extra: &[String],
    extra_env: &[&str],
) -> Result<Action, CoreError> {
    let script = proton_script(cfg)?;
    let mut args = proton_env_args(&script, data_path, extra_env);
    args.push(exe.to_string_lossy().to_string());
    args.extend(extra.iter().cloned());
    Ok(Action::Run { program: "env".into(), args })
}

/// STEAM_COMPAT_DATA_PATH из пути префикса: если это `.../pfx`, берём родителя.
fn compat_data_path(prefix: &Path) -> PathBuf {
    if prefix.file_name().map(|n| n == "pfx").unwrap_or(false) {
        prefix.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| prefix.to_path_buf())
    } else {
        prefix.to_path_buf()
    }
}

/// Аргументы установщика Battle.net: язык русский, путь по умолчанию внутри C: префикса.
fn installer_args() -> Vec<String> {
    vec![
        "--lang=ruRU".into(),
        "--installpath=C:\\Program Files (x86)\\Battle.net".into(),
    ]
}

/// Действие запуска установщика Battle.net в нашем префиксе под выбранным Proton
/// (через скрипт proton, иначе Agent.exe не запускается).
pub fn installer_run_action(cfg: &Config, installer: &Path) -> Result<Action, CoreError> {
    #[cfg(unix)]
    {
        run_via_proton(cfg, &bnet_dir(cfg), installer, &installer_args(), &["WINEDLLOVERRIDES=locationapi=d"])
    }
    #[cfg(windows)]
    {
        let _ = cfg;
        Ok(Action::Run {
            program: installer.to_string_lossy().to_string(),
            args: installer_args(),
        })
    }
}

/// Скачать установщик и подготовить действие его запуска (шаг 1 кнопки «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET»).
/// Сначала проверяем Proton, чтобы не качать впустую.
pub fn install_action(cfg: &Config, http: &dyn HttpClient) -> Result<(Action, PathBuf), CoreError> {
    ensure_proton_compat(cfg)?;
    if !cfg!(windows) {
        proton_script(cfg)?;
    }
    let _ = ensure_software_rendering(cfg);
    let installer = download_installer(cfg, http)?;
    let action = installer_run_action(cfg, &installer)?;
    Ok((action, installer))
}

/// Действие запуска Battle.net для игры: `Battle.net Launcher.exe --exec="launch <код>"`.
/// Клиент сам скачивает/обновляет игру и запускает её.
pub fn launch_game_via_battlenet_action(cfg: &Config, game: &Game) -> Result<Action, CoreError> {
    ensure_proton_compat(cfg)?;
    let exe = find_battlenet_exe(cfg).ok_or_else(|| {
        CoreError::new(
            "Лаунчер Battle.net не установлен. Настройки → BATTLE.NET → «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET»",
        )
    })?;
    let code = crate::providers::battlenet::product_code_of(game);
    let _ = ensure_software_rendering(cfg);
    let extra = vec!["--disable-gpu".to_string(), format!("--exec=launch {code}")];
    #[cfg(unix)]
    {
        run_via_proton(cfg, &bnet_dir(cfg), &exe, &extra, &[])
    }
    #[cfg(windows)]
    {
        let _ = cfg;
        Ok(Action::Run { program: exe.to_string_lossy().to_string(), args: extra })
    }
}

/// Преобразовать путь игры из product.db (Windows-путь вида `C:/Program Files (x86)/...`)
/// в путь файловой системы внутри Wine-префикса.
/// Префикс берётся из найденного product.db (`.../pfx/drive_c/...`), иначе наш собственный.
pub fn game_install_fs_path(cfg: &Config, raw: &str) -> Option<PathBuf> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.starts_with('/') || (raw.len() > 2 && raw.as_bytes()[1] == b':' && cfg!(windows)) {
        let p = PathBuf::from(raw);
        return p.exists().then_some(p);
    }
    let norm = raw.replace('\\', "/");
    let (drive, rest) = norm.split_once(":/")?;
    if !drive.eq_ignore_ascii_case("c") {
        return None;
    }
    let pfx = crate::providers::battlenet::BattlenetProvider::db_path(cfg)
        .and_then(|db| {
            let mut cur = db.parent()?.to_path_buf();
            loop {
                if cur.file_name().map(|n| n == "drive_c").unwrap_or(false) {
                    return cur.parent().map(|p| p.to_path_buf());
                }
                if !cur.pop() {
                    return None;
                }
            }
        })
        .or_else(|| {
            let p = prefix_dir(cfg);
            p.exists().then_some(p)
        })?;
    Some(pfx.join("drive_c").join(rest))
}

/// Отключить аппаратное ускорение интерфейса Battle.net в его конфиге
/// (`%APPDATA%/Battle.net/Battle.net.config`, ключ `Client.HardwareAcceleration = "false"`).
/// Причина: на этой машине (KDE Wayland + NVIDIA) CEF Battle.net с аппаратным рендером
/// оставляет окно входа чёрным (даже с --in-process-gpu). С software-рендером окно входа
/// отрисовывается и БЕЗ флагов (проверено), поэтому настройка переживает и перезапуск
/// клиента без аргументов (--updatepid).
/// Если конфига ещё нет, создаём минимальный: Battle.net подхватит его с первого запуска
/// (так окно после установки тоже отрисуется).
pub fn ensure_software_rendering(cfg: &Config) -> Result<(), CoreError> {
    // На Windows Battle.net работает нативно, Wine-префикса и его конфига нет.
    if cfg!(windows) {
        return Ok(());
    }
    let users = prefix_dir(cfg).join("drive_c/users");
    let mut target = users.join("steamuser/AppData/Roaming/Battle.net/Battle.net.config");
    if !target.exists() {
        if let Ok(rd) = std::fs::read_dir(&users) {
            for e in rd.flatten() {
                let p = e.path().join("AppData/Roaming/Battle.net/Battle.net.config");
                if p.is_file() {
                    target = p;
                    break;
                }
            }
        }
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut v: serde_json::Value = std::fs::read_to_string(&target)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(|v: &serde_json::Value| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    let obj = v.as_object_mut().expect("object");
    let client = obj.entry("Client").or_insert_with(|| serde_json::json!({}));
    if !client.is_object() {
        *client = serde_json::json!({});
    }
    client
        .as_object_mut()
        .expect("Client object")
        .insert("HardwareAcceleration".into(), serde_json::Value::String("false".into()));
    std::fs::write(&target, serde_json::to_string_pretty(&v)?)?;
    Ok(())
}

/// Основной exe Battle.net (Chromium-оболочка) рядом с найденным лаунчером.
/// `Battle.net Launcher.exe` — стартовый шим; флаги (--in-process-gpu, --exec) надёжнее
/// передавать именно `Battle.net.exe`.
pub fn find_battlenet_exe(cfg: &Config) -> Option<PathBuf> {
    let launcher = find_launcher_exe(cfg)?;
    let sibling = launcher.parent()?.join("Battle.net.exe");
    if sibling.is_file() {
        Some(sibling)
    } else {
        Some(launcher)
    }
}

/// Открыть сам Battle.net (экран входа / библиотека игр) через Proton с `--disable-gpu`.
/// Причина: CEF Battle.net с аппаратным рендером оставляет окно входа чёрным на этой машине
/// (проверено: и с --in-process-gpu, и без; под Proton Experimental и Proton 11.0).
/// `--disable-gpu` полностью переключает интерфейс на программный рендер и окно входа
/// рисуется (проверено). Дополнительно в Battle.net.config выставляем
/// HardwareAcceleration=false, чтобы и перезапуск клиента без аргументов рисовался.
pub fn launch_battlenet_action(cfg: &Config) -> Result<Action, CoreError> {
    ensure_proton_compat(cfg)?;
    let exe = find_battlenet_exe(cfg).ok_or_else(|| {
        CoreError::new(
            "Лаунчер Battle.net не установлен. Настройки → BATTLE.NET → «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET»",
        )
    })?;
    let _ = ensure_software_rendering(cfg);
    let extra = vec!["--disable-gpu".to_string()];
    #[cfg(unix)]
    {
        run_via_proton(cfg, &bnet_dir(cfg), &exe, &extra, &[])
    }
    #[cfg(windows)]
    {
        let _ = cfg;
        Ok(Action::Run { program: exe.to_string_lossy().to_string(), args: extra })
    }
}

/// Закрыть Battle.net и все процессы в его Wine-префиксе (`wineserver -k`):
/// спасает от зависшего/незакрываемого окна.
pub fn stop_battlenet(cfg: &Config) -> Result<(), CoreError> {
    #[cfg(unix)]
    {
        let script = proton_script(cfg)?;
        let server = script
            .parent()
            .map(|p| p.join("files/bin/wineserver"))
            .ok_or_else(|| CoreError::new("не найден wineserver рядом со скриптом proton"))?;
        let _ = Command::new(&server)
            .arg("-k")
            .env("WINEPREFIX", prefix_dir(cfg))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        Ok(())
    }
    #[cfg(windows)]
    {
        let _ = cfg;
        let _ = Command::new("taskkill")
            .args(["/IM", "Battle.net.exe", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        Ok(())
    }
}

/// Имена exe игры (нижний регистр, без пути) по коду продукта: для мониторинга процесса
/// (автозакрытие Battle.net после выхода из игры).
pub fn exe_names_for_code(code: &str) -> Vec<String> {
    exe_candidates(code)
        .iter()
        .filter_map(|p| Path::new(p).file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .collect()
}

/// Известные exe игр Battle.net по коду продукта (относительно папки установки игры).
fn exe_candidates(code: &str) -> &'static [&'static str] {
    match code.to_ascii_lowercase().as_str() {
        "wow" => &["_retail_/Wow.exe", "Wow.exe"],
        "wowf" | "wow_forever" => &["_forever_/Wow.exe", "Wow.exe"],
        "wowc" | "wow_classic" | "wow_classic_era" => {
            &["_classic_/Wow.exe", "_classic_era_/Wow.exe", "_anniversary_/Wow.exe", "Wow.exe"]
        }
        "wtcg" | "hs_beta" | "hearthstone" => &["Hearthstone.exe", "Hearthstone/Hearthstone.exe"],
        "fen" | "fenris" => &["Diablo IV.exe"],
        "d3" | "diablo3" | "d3cn" => &["Diablo III.exe", "Diablo III64.exe", "Diablo III/D3.exe"],
        "osi" => &["D2R.exe", "Diablo II Resurrected.exe"],
        "pro" | "prometheus" => &["Overwatch.exe", "_retail_/Overwatch.exe"],
        "s2" => &["StarCraft II.exe", "SC2_x64.exe", "Support64/SC2Switcher_x64.exe"],
        "w3" | "w3roc" | "w3tft" => &["Warcraft III.exe", "_retail_/Warcraft III.exe", "x86_64/Warcraft III.exe"],
        "hero" | "heroes" => &["Heroes of the Storm.exe", "Heroes of the Storm_x64.exe"],
        _ => &[],
    }
}

/// Найти исполняемый файл игры в её папке установки.
pub fn find_game_exe(cfg: &Config, game: &Game) -> Option<PathBuf> {
    let raw = game.install_path.as_deref().unwrap_or("");
    let dir = game_install_fs_path(cfg, raw)?;
    if !dir.is_dir() {
        return None;
    }
    let code = crate::providers::battlenet::product_code_of(game);
    for c in exe_candidates(&code) {
        let p = dir.join(c);
        if p.is_file() {
            return Some(p);
        }
    }
    // Фолбэк: единственный подходящий exe в корне папки игры (не служебный).
    let mut exes: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() && p.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                let n = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
                let service = n.starts_with("battle.net") || n.starts_with("agent") || n.starts_with("blizzard")
                    || n.starts_with("uninstall") || n == "crashreportclient.exe" || n == "worldofwarcraft error reporter.exe";
                if !service {
                    exes.push(p);
                }
            }
        }
    }
    if exes.len() == 1 {
        return Some(exes.remove(0));
    }
    None
}

/// Прямой запуск игры Battle.net без Battle.net и без Steam: exe игры через wine выбранного
/// Proton в том префиксе, где игра установлена (префикс из product.db или наш собственный).
pub fn launch_direct_action(cfg: &Config, game: &Game) -> Result<Action, CoreError> {
    ensure_proton_compat(cfg)?;
    let exe = find_game_exe(cfg, game).ok_or_else(|| {
        CoreError::new(format!(
            "не найден исполняемый файл игры «{}» ({}). Установите или обновите игру через Battle.net, затем нажмите ОБНОВИТЬ.",
            game.title,
            game.install_path.clone().unwrap_or_else(|| "папка установки неизвестна".into())
        ))
    })?;
    #[cfg(unix)]
    {
        // Префикс: тот же, что у product.db (если он в нашем префиксе — совпадёт), иначе наш.
        let pfx = game
            .install_path
            .as_deref()
            .and_then(|raw| {
                let norm = raw.replace('\\', "/");
                if !norm.starts_with('/') {
                    crate::providers::battlenet::BattlenetProvider::db_path(cfg).and_then(|db| {
                        let mut cur = db.parent()?.to_path_buf();
                        loop {
                            if cur.file_name().map(|n| n == "drive_c").unwrap_or(false) {
                                return cur.parent().map(|p| p.to_path_buf());
                            }
                            if !cur.pop() {
                                return None;
                            }
                        }
                    })
                } else {
                    None
                }
            })
            .unwrap_or_else(|| prefix_dir(cfg));
        run_via_proton(cfg, &compat_data_path(&pfx), &exe, &[], &[])
    }
    #[cfg(windows)]
    {
        let _ = cfg;
        Ok(Action::Run { program: exe.to_string_lossy().to_string(), args: vec![] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;
    use crate::net::HttpClient;
    use serde_json::json;

    fn with_home<R>(name: &str, f: impl FnOnce() -> R) -> R {
        let _g = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gl-bnetl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        let r = f();
        std::env::remove_var("812GLAUNCHER_HOME");
        let _ = std::fs::remove_dir_all(&dir);
        r
    }

    struct FakeHttp(&'static [u8]);
    impl HttpClient for FakeHttp {
        fn get(&self, _url: &str) -> Result<String, CoreError> {
            Err(CoreError::new("нет"))
        }
        fn get_bytes(&self, _url: &str) -> Result<Vec<u8>, CoreError> {
            Ok(self.0.to_vec())
        }
    }

    #[test]
    #[cfg(not(windows))]
    fn proton_compat_toggle_off_blocks_battlenet_on_linux() {
        let mut cfg = Config::default();
        cfg.battlenet.use_proton = false;
        let http = FakeHttp(b"MZ");
        let err = install_action(&cfg, &http).unwrap_err().to_string();
        assert!(err.contains("Proton-совместимость для Battle.net выключена"), "{err}");
        let mut game = Game::new(Store::Battlenet, "WoW", "World of Warcraft");
        game.installed = true;
        assert!(launch_game_via_battlenet_action(&cfg, &game).is_err());
        assert!(launch_direct_action(&cfg, &game).is_err());
    }

    #[test]
    fn download_installer_checks_pe_and_saves_to_base_dir() {
        with_home("download", || {
            let mut cfg = Config::default();
            cfg.downloads.install_dir = "/tmp/gl-test-games".into();
            // мелкий ответ — ошибка
            let bad = FakeHttp(b"MZ too small");
            assert!(download_installer(&cfg, &bad).is_err());
            // валидный PE-заголовок и достаточный размер
            let mut bytes = vec![b'M', b'Z'];
            bytes.resize(150_000, 0);
            let http = FakeHttp(Box::leak(bytes.into_boxed_slice()));
            let p = download_installer(&cfg, &http).unwrap();
            assert_eq!(p, PathBuf::from("/tmp/gl-test-games/Battle.net/Battle.net-Setup.exe"));
            assert!(p.is_file());
            let _ = std::fs::remove_dir_all("/tmp/gl-test-games");
        });
    }

    #[test]
    fn paths_follow_downloads_install_dir() {
        let mut cfg = Config::default();
        cfg.downloads.install_dir = "/mnt/Games812".into();
        assert_eq!(bnet_dir(&cfg), PathBuf::from("/mnt/Games812/Battle.net"));
        assert_eq!(prefix_dir(&cfg), PathBuf::from("/mnt/Games812/Battle.net/pfx"));
        assert_eq!(installer_path(&cfg), PathBuf::from("/mnt/Games812/Battle.net/Battle.net-Setup.exe"));
        cfg.downloads.install_dir = String::new();
        assert!(bnet_dir(&cfg).ends_with("Games/Battle.net"));
    }

    #[test]
    fn actions_run_through_proton_script() {
        with_home("proton", || {
            let tmp = std::env::temp_dir().join(format!("gl-bnetl-proton-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            let games = tmp.join("games");
            // фейковый Steam с Proton: <root>/steamapps/common/Proton 99/proton
            let steam_root = tmp.join("steam");
            let proton_dir = steam_root.join("steamapps/common/Proton 99");
            std::fs::create_dir_all(proton_dir.join("files/bin")).unwrap();
            std::fs::create_dir_all(proton_dir.join("files/lib/wine")).unwrap();
            let script = proton_dir.join("proton");
            std::fs::write(&script, "#!/bin/sh\n").unwrap();
            std::fs::write(proton_dir.join("files/bin/wine"), b"").unwrap();
            let version = proton_dir.join("version_name");
            std::fs::write(&version, "Proton 99").unwrap();

            let mut cfg = Config::default();
            cfg.downloads.install_dir = games.to_string_lossy().to_string();
            cfg.steam.local_roots = vec![steam_root.to_string_lossy().to_string()];
            cfg.proton.enabled = true;
            cfg.proton.tool = script.to_string_lossy().to_string();

            // установщик: env STEAM_COMPAT_DATA_PATH=<база>/Battle.net ... <proton> run <installer> --lang=ruRU
            let inst = installer_path(&cfg);
            let a = installer_run_action(&cfg, &inst).unwrap();
            let Action::Run { program, args } = a else { panic!("ожидался Run") };
            assert_eq!(program, "env");
            assert!(args.iter().any(|x| x == &format!("STEAM_COMPAT_DATA_PATH={}", bnet_dir(&cfg).display())));
            let run_pos = args.iter().position(|x| x == "run").expect("нет run");
            assert_eq!(args[run_pos - 1], script.to_string_lossy());
            assert_eq!(args[run_pos + 1], inst.to_string_lossy());
            assert!(args.iter().any(|x| x == "--lang=ruRU"));
            assert!(!args.iter().any(|x| x.starts_with("WINEPREFIX=")), "WINEPREFIX не передаём: его ставит proton");

            // Battle.net launcher: --exec=launch <код>
            let pfx = prefix_dir(&cfg);
            let bn = pfx.join("drive_c/Program Files (x86)/Battle.net");
            std::fs::create_dir_all(&bn).unwrap();
            std::fs::write(bn.join("Battle.net Launcher.exe"), b"MZ").unwrap();
            std::fs::write(bn.join("Battle.net.exe"), b"MZ").unwrap();
            let mut g = Game::new(Store::Battlenet, "WoWF", "World of Warcraft: Forever");
            g.extra = json!({ "product_code": "WoWF" });
            let a = launch_game_via_battlenet_action(&cfg, &g).unwrap();
            let Action::Run { args, .. } = a else { panic!("ожидался Run") };
            assert!(args.iter().any(|x| x == "--exec=launch WoWF"));
            assert!(args.iter().any(|x| x == "--disable-gpu"), "нужен --disable-gpu");
            assert!(!args.iter().any(|x| x == "--in-process-gpu"));
            // и HardwareAcceleration=false записан в Battle.net.config
            let cf = prefix_dir(&cfg).join("drive_c/users/steamuser/AppData/Roaming/Battle.net/Battle.net.config");
            let txt = std::fs::read_to_string(&cf).unwrap();
            let jv: serde_json::Value = serde_json::from_str(&txt).unwrap();
            assert_eq!(jv["Client"]["HardwareAcceleration"], "false");

            // «ОТКРЫТЬ BATTLE.NET»: Battle.net.exe --disable-gpu (без --exec)
            let a = launch_battlenet_action(&cfg).unwrap();
            let Action::Run { args, .. } = a else { panic!("ожидался Run") };
            let pos = args.iter().position(|x| x == "run").unwrap();
            assert!(args[pos + 1].ends_with("Battle.net.exe"));
            assert_eq!(args[pos + 2], "--disable-gpu");
            let _ = std::fs::remove_dir_all(&tmp);
        });
    }

    #[test]
    fn experimental_falls_back_to_stable_proton_for_battlenet() {
        with_home("exp", || {
            let tmp = std::env::temp_dir().join(format!("gl-bnetl-exp-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            let steam_root = tmp.join("steam");
            let mk = |name: &str| -> PathBuf {
                let d = steam_root.join("steamapps/common").join(name);
                std::fs::create_dir_all(d.join("files/bin")).unwrap();
                std::fs::write(d.join("files/bin/wine"), b"").unwrap();
                std::fs::write(d.join("version_name"), format!("{name}\n")).unwrap();
                let s = d.join("proton");
                std::fs::write(&s, "#!/bin/sh\n").unwrap();
                s
            };
            let exp = mk("Proton - Experimental");
            let p10 = mk("Proton 10.0");
            let p11 = mk("Proton 11.0");
            let mut cfg = Config::default();
            cfg.downloads.install_dir = tmp.join("games").to_string_lossy().to_string();
            cfg.steam.local_roots = vec![steam_root.to_string_lossy().to_string()];
            cfg.proton.enabled = true;
            cfg.proton.tool = exp.to_string_lossy().to_string();

            // выбран Experimental -> для Battle.net берётся стабильный Proton 11.0 (старшая версия)
            let (script, name) = pick_battlenet_proton(&cfg).unwrap();
            assert_eq!(script, p11);
            assert_eq!(name, "Proton 11.0");
            assert_eq!(proton_used_name(&cfg), "Proton 11.0");

            // стабильный выбран - используется он как есть
            cfg.proton.tool = p10.to_string_lossy().to_string();
            assert_eq!(pick_battlenet_proton(&cfg).unwrap().0, p10);
            let _ = std::fs::remove_dir_all(&tmp);
        });
    }

    #[test]
    fn finds_launcher_and_game_exe_in_prefix() {
        with_home("find", || {
            let tmp = std::env::temp_dir().join(format!("gl-bnetl-find-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            let mut cfg = Config::default();
            cfg.downloads.install_dir = tmp.to_string_lossy().to_string();
            // launcher в нашем префиксе
            let bn = tmp.join("Battle.net/pfx/drive_c/Program Files (x86)/Battle.net");
            std::fs::create_dir_all(&bn).unwrap();
            std::fs::write(bn.join("Battle.net Launcher.exe"), b"MZ").unwrap();
            assert_eq!(find_launcher_exe(&cfg).unwrap(), bn.join("Battle.net Launcher.exe"));

            // игра: product.db нашего префикса + папка WoW Forever
            let agent = tmp.join("Battle.net/pfx/drive_c/ProgramData/Battle.net/Agent");
            std::fs::create_dir_all(&agent).unwrap();
            std::fs::write(agent.join("product.db"), b"x").unwrap();
            let wowf = tmp.join("Battle.net/pfx/drive_c/Program Files/World of Warcraft/_forever_");
            std::fs::create_dir_all(&wowf).unwrap();
            std::fs::write(wowf.join("Wow.exe"), b"MZ").unwrap();
            let mut g = Game::new(Store::Battlenet, "WoWF", "World of Warcraft: Forever");
            g.install_path = Some("C:/Program Files/World of Warcraft".into());
            g.extra = json!({ "product_code": "WoWF" });
            assert_eq!(find_game_exe(&cfg, &g).unwrap(), wowf.join("Wow.exe"));

            // Classic лежит в _classic_
            let wowc = tmp.join("Battle.net/pfx/drive_c/Program Files/World of Warcraft/_classic_");
            std::fs::create_dir_all(&wowc).unwrap();
            std::fs::write(wowc.join("Wow.exe"), b"MZ").unwrap();
            let mut gc = Game::new(Store::Battlenet, "WoWC", "World of Warcraft Classic");
            gc.install_path = Some("C:/Program Files/World of Warcraft".into());
            gc.extra = json!({ "product_code": "WoWC" });
            assert_eq!(find_game_exe(&cfg, &gc).unwrap(), wowc.join("Wow.exe"));
            let _ = std::fs::remove_dir_all(&tmp);
        });
    }
}
