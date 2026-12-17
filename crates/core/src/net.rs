use std::process::Command;

use crate::error::CoreError;

/// HTTP-клиент, который получают провайдеры. Абстракция нужна,
/// чтобы ядро тестировалось без сети (в тестах подставляется мок).
pub trait HttpClient: Send + Sync {
    fn get(&self, url: &str) -> Result<String, CoreError>;

    /// GET с заголовком Authorization: Bearer ***
    fn get_with_bearer(&self, url: &str, bearer: &str) -> Result<String, CoreError> {
        let _ = (url, bearer);
        Err(CoreError::new("get_with_bearer не поддерживается этим HTTP-клиентом"))
    }

    /// GET бинарного файла (скачивание движка загрузки Epic и т.п.).
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, CoreError> {
        let _ = url;
        Err(CoreError::new("get_bytes не поддерживается этим HTTP-клиентом"))
    }

    /// GET бинарного ответа с заголовком Cookie (внутренний API магазина Steam).
    fn get_bytes_with_cookie(&self, url: &str, cookie: &str) -> Result<Vec<u8>, CoreError> {
        let _ = (url, cookie);
        Err(CoreError::new("get_bytes_with_cookie не поддерживается этим HTTP-клиентом"))
    }

    /// POST application/x-www-form-urlencoded с Basic- или Bearer-авторизацией.
    fn post_form(
        &self,
        url: &str,
        form: &[(&str, &str)],
        basic: Option<(&str, &str)>,
        bearer: Option<&str>,
    ) -> Result<String, CoreError> {
        let _ = (url, form, basic, bearer);
        Err(CoreError::new("post_form не поддерживается этим HTTP-клиентом"))
    }
}

/// Настоящий HTTP-клиент на ureq (rustls, без OpenSSL).
pub struct UreqClient;

const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);

impl UreqClient {
    /// ureq возвращает Err на коды 4xx/5xx, но тело ответа (JSON с ошибкой) нам нужно.
    fn body(res: Result<ureq::Response, ureq::Error>) -> Result<String, CoreError> {
        match res {
            Ok(resp) => resp.into_string().map_err(|e| CoreError::new(format!("http body: {e}"))),
            Err(ureq::Error::Status(code, resp)) => {
                let text = resp.into_string().unwrap_or_default();
                Err(CoreError::new(format!("http {code}: {}", text.chars().take(300).collect::<String>())))
            }
            Err(e) => Err(CoreError::new(format!("http: {e}"))),
        }
    }
}

impl HttpClient for UreqClient {
    fn get(&self, url: &str) -> Result<String, CoreError> {
        let res = ureq::get(url).timeout(TIMEOUT).call();
        Self::body(res)
    }

    fn get_with_bearer(&self, url: &str, bearer: &str) -> Result<String, CoreError> {
        let res = ureq::get(url)
            .timeout(TIMEOUT)
            .set("Authorization", &format!("Bearer {bearer}"))
            .call();
        Self::body(res)
    }

    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, CoreError> {
        let res = ureq::get(url).timeout(std::time::Duration::from_secs(120)).call();
        match res {
            Ok(resp) => {
                let mut buf = Vec::new();
                resp.into_reader()
                    .read_to_end(&mut buf)
                    .map_err(|e| CoreError::new(format!("http bytes: {e}")))?;
                Ok(buf)
            }
            Err(ureq::Error::Status(code, _)) => Err(CoreError::new(format!("http {code} при скачивании"))),
            Err(e) => Err(CoreError::new(format!("http: {e}"))),
        }
    }

    fn get_bytes_with_cookie(&self, url: &str, cookie: &str) -> Result<Vec<u8>, CoreError> {
        let res = ureq::get(url)
            .timeout(TIMEOUT)
            .set("Cookie", cookie)
            .set(
                "User-Agent",
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            )
            .set("Accept", "*/*")
            .call();
        match res {
            Ok(resp) => {
                let mut buf = Vec::new();
                resp.into_reader()
                    .read_to_end(&mut buf)
                    .map_err(|e| CoreError::new(format!("http cookie bytes: {e}")))?;
                Ok(buf)
            }
            Err(ureq::Error::Status(code, _)) => Err(CoreError::new(format!("http {code} (магазин Steam)"))),
            Err(e) => Err(CoreError::new(format!("http: {e}"))),
        }
    }

    fn post_form(
        &self,
        url: &str,
        form: &[(&str, &str)],
        basic: Option<(&str, &str)>,
        bearer: Option<&str>,
    ) -> Result<String, CoreError> {
        let mut req = ureq::post(url).timeout(TIMEOUT);
        if let Some((user, pass)) = basic {
            let token = crate::auth::base64_encode(format!("{user}:{pass}").as_bytes());
            req = req.set("Authorization", &format!("Basic {token}"));
        }
        if let Some(token) = bearer {
            req = req.set("Authorization", &format!("Bearer {token}"));
        }
        let res = req.send_form(form);
        Self::body(res)
    }
}

/// Результат запуска внешней программы (например, legendary).
#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Запуск внешних CLI-инструментов. Тоже абстракция для тестов.
pub trait CommandRunner: Send + Sync {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput, CoreError>;
}

/// Настоящий запуск процесса. Ошибка запуска (программа не найдена)
/// возвращается как Err, ненулевой код выхода - как Ok(success=false).
pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput, CoreError> {
        let out = Command::new(program)
            .args(args)
            .output()
            .map_err(|e| CoreError::new(format!("не удалось запустить {program}: {e}")))?;
        Ok(CommandOutput {
            success: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
        })
    }
}
