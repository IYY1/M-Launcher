//! قارئ بسيط لصيغة Valve النصية (VDF/ACF) اللي يستخدمها Steam.

#[derive(Debug, Clone)]
pub enum Value {
    Str(String),
    Obj(Vec<(String, Value)>),
}

impl Value {
    /// يدور المفتاح بدون فرق بين الأحرف الكبيرة والصغيرة.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries()
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Str(s) => Some(s),
            Value::Obj(_) => None,
        }
    }

    pub fn entries(&self) -> &[(String, Value)] {
        match self {
            Value::Obj(e) => e,
            Value::Str(_) => &[],
        }
    }
}

enum Token {
    Open,
    Close,
    Text(String),
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(other) => s.push(other),
                            None => {}
                        },
                        _ => s.push(c),
                    }
                }
                out.push(Token::Text(s));
            }
            _ => {
                let mut s = String::from(c);
                while let Some(&n) = chars.peek() {
                    if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                        break;
                    }
                    s.push(n);
                    chars.next();
                }
                out.push(Token::Text(s));
            }
        }
    }
    out
}

fn object(tokens: &mut std::vec::IntoIter<Token>) -> Value {
    let mut entries = Vec::new();
    while let Some(tok) = tokens.next() {
        let key = match tok {
            Token::Close => break,
            Token::Open => continue,
            Token::Text(k) => k,
        };
        match tokens.next() {
            Some(Token::Open) => entries.push((key, object(tokens))),
            Some(Token::Text(v)) => entries.push((key, Value::Str(v))),
            Some(Token::Close) | None => break,
        }
    }
    Value::Obj(entries)
}

/// يرجع كائن فيه مفاتيح المستوى الأول. ما يفشل: الملف الخربان يرجع اللي قدر يقراه.
pub fn parse(text: &str) -> Value {
    object(&mut tokens(text).into_iter())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_and_escapes() {
        let v = parse(
            r#"
            // تعليق
            "libraryfolders"
            {
                "0" { "path" "C:\\Program Files (x86)\\Steam" "apps" { "620" "123" } }
                "1" { "path" "D:\\SteamLibrary" }
            }"#,
        );
        let root = v.get("LibraryFolders").unwrap();
        assert_eq!(root.entries().len(), 2);
        assert_eq!(
            root.get("0").unwrap().str("path"),
            Some(r"C:\Program Files (x86)\Steam")
        );
        assert_eq!(root.get("1").unwrap().str("path"), Some(r"D:\SteamLibrary"));
        assert_eq!(root.get("0").unwrap().get("apps").unwrap().str("620"), Some("123"));
    }

    #[test]
    fn survives_garbage() {
        assert!(parse("\"a\" { \"b\"").get("a").is_some());
        assert!(parse("").entries().is_empty());
    }
}
