//! Минимальный парсер формата Valve KeyValues (libraryfolders.vdf, appmanifest_*.acf).
//! Без внешних зависимостей: только то, что реально нужно для сканирования Steam.

use crate::error::CoreError;

#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Str(String),
    Map(Vec<(String, Vdf)>),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokenize(input: &str) -> Result<Vec<Tok>, CoreError> {
    let mut toks = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        match c {
            '{' => {
                chars.next();
                toks.push(Tok::Open);
            }
            '}' => {
                chars.next();
                toks.push(Tok::Close);
            }
            '[' => {
                // Условные платформенные блоки [$WIN32] пропускаем.
                chars.next();
                for ch in chars.by_ref() {
                    if ch == ']' {
                        break;
                    }
                }
            }
            '"' => {
                chars.next();
                let mut s = String::new();
                let mut closed = false;
                while let Some(ch) = chars.next() {
                    match ch {
                        '\\' => {
                            if let Some(n) = chars.next() {
                                match n {
                                    'n' => s.push('\n'),
                                    't' => s.push('\t'),
                                    '\\' => s.push('\\'),
                                    '"' => s.push('"'),
                                    other => {
                                        s.push('\\');
                                        s.push(other);
                                    }
                                }
                            }
                        }
                        '"' => {
                            closed = true;
                            break;
                        }
                        other => s.push(other),
                    }
                }
                if !closed {
                    return Err(CoreError::new("vdf: незакрытая кавычка"));
                }
                toks.push(Tok::Str(s));
            }
            _ => {
                let mut s = String::new();
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() || ch == '{' || ch == '}' || ch == '"' {
                        break;
                    }
                    s.push(ch);
                    chars.next();
                }
                toks.push(Tok::Str(s));
            }
        }
    }
    Ok(toks)
}

pub fn parse(input: &str) -> Result<Vdf, CoreError> {
    let toks = tokenize(input)?;
    let mut i = 0;
    let map = parse_map(&toks, &mut i, false)?;
    Ok(Vdf::Map(map))
}

fn parse_map(toks: &[Tok], i: &mut usize, inside: bool) -> Result<Vec<(String, Vdf)>, CoreError> {
    let mut entries = Vec::new();
    while *i < toks.len() {
        match &toks[*i] {
            Tok::Close => {
                if inside {
                    *i += 1;
                    return Ok(entries);
                }
                return Err(CoreError::new("vdf: лишняя закрывающая скобка"));
            }
            Tok::Open => return Err(CoreError::new("vdf: неожиданная открывающая скобка")),
            Tok::Str(key) => {
                let key = key.clone();
                *i += 1;
                if *i >= toks.len() {
                    return Err(CoreError::new("vdf: ключ без значения"));
                }
                match &toks[*i] {
                    Tok::Open => {
                        *i += 1;
                        let m = parse_map(toks, i, true)?;
                        entries.push((key, Vdf::Map(m)));
                    }
                    Tok::Str(v) => {
                        let v = v.clone();
                        *i += 1;
                        entries.push((key, Vdf::Str(v)));
                    }
                    Tok::Close => return Err(CoreError::new("vdf: ключ без значения")),
                }
            }
        }
    }
    if inside {
        return Err(CoreError::new("vdf: не закрыта фигурная скобка"));
    }
    Ok(entries)
}

impl Vdf {
    /// Поиск по ключу без учёта регистра.
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(m) => m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(m) => m,
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_kv() {
        let text = r#"
            "libraryfolders"
            {
                "0"
                {
                    "path"      "/home/user/.local/share/Steam"
                    "label"     ""
                    "apps" { "730" "0" }
                }
                "1"
                {
                    "path" "D:\\SteamLibrary"
                }
            }
        "#;
        let v = parse(text).unwrap();
        let folders = v.get("libraryfolders").unwrap();
        assert_eq!(folders.entries().len(), 2);
        assert_eq!(folders.get("0").unwrap().get("path").unwrap().as_str(), Some("/home/user/.local/share/Steam"));
        assert_eq!(folders.get("1").unwrap().get("path").unwrap().as_str(), Some("D:\\SteamLibrary"));
    }

    #[test]
    fn unclosed_brace_is_error() {
        assert!(parse("\"a\" { \"b\" \"c\"").is_err());
    }
}
