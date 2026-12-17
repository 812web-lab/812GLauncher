//! Локальные профили пользователей: пользователь сам регистрируется и выбирает ник.
//! Хранятся в data_dir/profiles.json. Вход через Telegram (OAuth) добавляется отдельно:
//! у профиля есть необязательное поле telegram_id.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub id: String,
    pub nickname: String,
    #[serde(default)]
    pub telegram_id: Option<String>,
    #[serde(default)]
    pub created_epoch: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfilesData {
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub current: Option<String>,
}

pub fn path() -> PathBuf {
    crate::paths::data_dir().join("profiles.json")
}

pub fn load() -> ProfilesData {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save(data: &ProfilesData) -> Result<(), CoreError> {
    let p = path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(p, serde_json::to_string_pretty(data)?)?;
    Ok(())
}

/// Проверка ника: 2..=24 символа, без управляющих, только буквы/цифры/пробел/-/_/точка.
pub fn validate_nickname(raw: &str) -> Result<String, CoreError> {
    let nick = raw.trim();
    let len = nick.chars().count();
    if len < 2 || len > 24 {
        return Err(CoreError::new("ник должен быть от 2 до 24 символов"));
    }
    let ok = nick.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'));
    if !ok {
        return Err(CoreError::new("ник: можно буквы, цифры, пробел, - _ ."));
    }
    Ok(nick.to_string())
}

/// Регистрирует профиль и делает его текущим.
pub fn register(raw_nickname: &str) -> Result<Profile, CoreError> {
    let nickname = validate_nickname(raw_nickname)?;
    let mut data = load();
    if data.profiles.iter().any(|p| p.nickname.to_lowercase() == nickname.to_lowercase()) {
        return Err(CoreError::new("такой ник уже занят"));
    }
    let id = format!("p{}_{}", crate::playtime::now_epoch(), data.profiles.len() + 1);
    let profile = Profile {
        id: id.clone(),
        nickname,
        telegram_id: None,
        created_epoch: crate::playtime::now_epoch(),
    };
    data.profiles.push(profile.clone());
    data.current = Some(id);
    save(&data)?;
    Ok(profile)
}

/// Делает профиль текущим.
pub fn switch(id: &str) -> Result<Profile, CoreError> {
    let mut data = load();
    let profile = data
        .profiles
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(|| CoreError::new("профиль не найден"))?;
    data.current = Some(profile.id.clone());
    save(&data)?;
    Ok(profile)
}

/// Выход из текущего профиля (он остаётся в списке).
pub fn logout() -> Result<(), CoreError> {
    let mut data = load();
    data.current = None;
    save(&data)
}

/// Текущий профиль, если выбран.
pub fn current(data: &ProfilesData) -> Option<Profile> {
    let id = data.current.as_ref()?;
    data.profiles.iter().find(|p| &p.id == id).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn with_temp_home<T>(f: impl FnOnce() -> T) -> T {
        let _guard = crate::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "gl-profiles-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("812GLAUNCHER_HOME", &dir);
        let r = f();
        std::env::remove_var("812GLAUNCHER_HOME");
        r
    }

    #[test]
    fn validation_rules() {
        assert!(validate_nickname("Мирослав").is_ok());
        assert!(validate_nickname("x").is_err());
        assert!(validate_nickname(&"a".repeat(25)).is_err());
        assert!(validate_nickname("bad<script>").is_err());
    }

    #[test]
    fn register_switch_logout_flow() {
        with_temp_home(|| {
            let p = register("Мирослав").unwrap();
            assert_eq!(p.nickname, "Мирослав");
            assert_eq!(current(&load()).unwrap().id, p.id);
            assert!(register("мирослав").is_err()); // ник занят без учёта регистра
            let p2 = register("Гость").unwrap();
            assert_eq!(current(&load()).unwrap().id, p2.id);
            switch(&p.id).unwrap();
            assert_eq!(current(&load()).unwrap().nickname, "Мирослав");
            logout().unwrap();
            assert!(current(&load()).is_none());
            assert_eq!(load().profiles.len(), 2);
        });
    }
}
