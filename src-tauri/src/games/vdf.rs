//! Mini-Parser für Valves Textformat (VDF/ACF), z. B.
//!   "AppState" { "appid" "730" "name" "Counter-Strike 2" }

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum Value {
    Str(String),
    Obj(Obj),
}

pub type Obj = HashMap<String, Value>;

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_obj(&self) -> Option<&Obj> {
        match self {
            Value::Obj(o) => Some(o),
            _ => None,
        }
    }
}

/// Schlüssel ohne Rücksicht auf Groß-/Kleinschreibung suchen ("appid" vs. "AppID")
pub fn get<'a>(obj: &'a Obj, key: &str) -> Option<&'a Value> {
    obj.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
}

pub fn get_str<'a>(obj: &'a Obj, key: &str) -> Option<&'a str> {
    get(obj, key).and_then(Value::as_str)
}

pub fn parse(text: &str) -> Obj {
    let tokens = tokenize(text);
    let mut pos = 0;
    parse_obj(&tokens, &mut pos)
}

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokenize(text: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(other) => s.push(other),
                            None => break,
                        },
                        '"' => break,
                        _ => s.push(c),
                    }
                }
                out.push(Tok::Str(s));
            }
            '/' if chars.peek() == Some(&'/') => {
                // Kommentar bis Zeilenende
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            _ => {
                // Wert ohne Anführungszeichen
                let mut s = String::from(c);
                while let Some(&n) = chars.peek() {
                    if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                        break;
                    }
                    s.push(n);
                    chars.next();
                }
                out.push(Tok::Str(s));
            }
        }
    }
    out
}

fn parse_obj(tokens: &[Tok], pos: &mut usize) -> Obj {
    let mut obj = Obj::new();
    while *pos < tokens.len() {
        match &tokens[*pos] {
            Tok::Close => {
                *pos += 1;
                break;
            }
            Tok::Open => {
                *pos += 1; // verirrte Klammer überspringen
            }
            Tok::Str(key) => {
                let key = key.clone();
                *pos += 1;
                match tokens.get(*pos) {
                    Some(Tok::Open) => {
                        *pos += 1;
                        let child = parse_obj(tokens, pos);
                        obj.insert(key, Value::Obj(child));
                    }
                    Some(Tok::Str(v)) => {
                        obj.insert(key, Value::Str(v.clone()));
                        *pos += 1;
                    }
                    _ => break,
                }
            }
        }
    }
    obj
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_library_folders() {
        let text = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"apps"
		{
			"228980"		"123"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}"#;
        let root = parse(text);
        let lf = get(&root, "LibraryFolders").unwrap().as_obj().unwrap();
        assert_eq!(get_str(lf.get("0").unwrap().as_obj().unwrap(), "path"), Some(r"C:\Program Files (x86)\Steam"));
        assert_eq!(get_str(lf.get("1").unwrap().as_obj().unwrap(), "path"), Some(r"D:\SteamLibrary"));
    }
}
