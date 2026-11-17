use std::collections::BTreeMap;
use std::fmt;

/// Zero-dependency JSON AST and parser/serializer tailored for OpenAI & llama.cpp payloads.
#[derive(Clone, Debug, PartialEq)]
pub enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(BTreeMap<String, JsonVal>),
}

impl JsonVal {
    pub fn obj() -> Self {
        JsonVal::Obj(BTreeMap::new())
    }

    pub fn arr() -> Self {
        JsonVal::Arr(Vec::new())
    }

    pub fn insert(&mut self, k: &str, v: JsonVal) {
        if let JsonVal::Obj(ref mut map) = self {
            map.insert(k.to_string(), v);
        }
    }

    pub fn push(&mut self, v: JsonVal) {
        if let JsonVal::Arr(ref mut vec) = self {
            vec.push(v);
        }
    }

    pub fn get(&self, k: &str) -> Option<&JsonVal> {
        if let JsonVal::Obj(ref map) = self {
            map.get(k)
        } else {
            None
        }
    }

    pub fn get_str(&self, k: &str) -> Option<&str> {
        self.get(k).and_then(|v| v.as_str())
    }

    pub fn get_f64(&self, k: &str) -> Option<f64> {
        self.get(k).and_then(|v| v.as_f64())
    }

    pub fn get_bool(&self, k: &str) -> Option<bool> {
        self.get(k).and_then(|v| v.as_bool())
    }

    pub fn as_str(&self) -> Option<&str> {
        if let JsonVal::Str(ref s) = self {
            Some(s.as_str())
        } else {
            None
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        if let JsonVal::Num(n) = self {
            Some(*n)
        } else {
            None
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        if let JsonVal::Bool(b) = self {
            Some(*b)
        } else {
            None
        }
    }

    pub fn as_arr(&self) -> Option<&Vec<JsonVal>> {
        if let JsonVal::Arr(ref a) = self {
            Some(a)
        } else {
            None
        }
    }

    pub fn as_obj(&self) -> Option<&BTreeMap<String, JsonVal>> {
        if let JsonVal::Obj(ref o) = self {
            Some(o)
        } else {
            None
        }
    }

    pub fn parse(input: &str) -> Result<JsonVal, String> {
        let mut p = Parser {
            chars: input.chars().collect(),
            pos: 0,
        };
        p.skip_ws();
        let val = p.parse_val()?;
        p.skip_ws();
        Ok(val)
    }

    pub fn to_json_string(&self) -> String {
        format!("{}", self)
    }
}

pub fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

impl fmt::Display for JsonVal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JsonVal::Null => write!(f, "null"),
            JsonVal::Bool(b) => write!(f, "{}", if *b { "true" } else { "false" }),
            JsonVal::Num(n) => {
                if n.is_nan() || n.is_infinite() {
                    write!(f, "0.0")
                } else if n.fract() == 0.0 && n.abs() < 1e15 {
                    write!(f, "{}", *n as i64)
                } else {
                    write!(f, "{}", n)
                }
            }
            JsonVal::Str(s) => write!(f, "\"{}\"", escape_json_str(s)),
            JsonVal::Arr(arr) => {
                write!(f, "[")?;
                for (i, item) in arr.iter().enumerate() {
                    if i > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "{}", item)?;
                }
                write!(f, "]")
            }
            JsonVal::Obj(map) => {
                write!(f, "{{")?;
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "\"{}\":{}", escape_json_str(k), v)?;
                }
                write!(f, "}}")
            }
        }
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn skip_ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next_char(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn parse_val(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        match self.peek() {
            Some('"') => self.parse_str().map(JsonVal::Str),
            Some('{') => self.parse_obj(),
            Some('[') => self.parse_arr(),
            Some('t') | Some('f') => self.parse_bool(),
            Some('n') => self.parse_null(),
            Some(c) if c == '-' || c.is_ascii_digit() => self.parse_num(),
            Some(c) => Err(format!("Unexpected char '{}' at pos {}", c, self.pos)),
            None => Err("Unexpected EOF".to_string()),
        }
    }

    fn parse_str(&mut self) -> Result<String, String> {
        if self.next_char() != Some('"') {
            return Err("Expected '\"'".to_string());
        }
        let mut s = String::new();
        while let Some(c) = self.next_char() {
            if c == '"' {
                return Ok(s);
            } else if c == '\\' {
                let esc = self.next_char().ok_or("Unexpected EOF in escape")?;
                match esc {
                    '"' => s.push('"'),
                    '\\' => s.push('\\'),
                    '/' => s.push('/'),
                    'b' => s.push('\u{08}'),
                    'f' => s.push('\u{0C}'),
                    'n' => s.push('\n'),
                    'r' => s.push('\r'),
                    't' => s.push('\t'),
                    'u' => {
                        let mut hex = String::new();
                        for _ in 0..4 {
                            hex.push(self.next_char().ok_or("EOF in unicode escape")?);
                        }
                        let code = u32::from_str_radix(&hex, 16)
                            .map_err(|_| format!("Invalid unicode escape: {}", hex))?;
                        if let Some(ch) = char::from_u32(code) {
                            s.push(ch);
                        }
                    }
                    other => s.push(other),
                }
            } else {
                s.push(c);
            }
        }
        Err("Unterminated string".to_string())
    }

    fn parse_obj(&mut self) -> Result<JsonVal, String> {
        self.next_char(); // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.next_char();
            return Ok(JsonVal::Obj(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_str()?;
            self.skip_ws();
            if self.next_char() != Some(':') {
                return Err(format!("Expected ':' at pos {}", self.pos));
            }
            let val = self.parse_val()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.next_char();
                }
                Some('}') => {
                    self.next_char();
                    return Ok(JsonVal::Obj(map));
                }
                other => return Err(format!("Expected ',' or '}}', got {:?} at pos {}", other, self.pos)),
            }
        }
    }

    fn parse_arr(&mut self) -> Result<JsonVal, String> {
        self.next_char(); // '['
        let mut vec = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.next_char();
            return Ok(JsonVal::Arr(vec));
        }
        loop {
            let val = self.parse_val()?;
            vec.push(val);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.next_char();
                }
                Some(']') => {
                    self.next_char();
                    return Ok(JsonVal::Arr(vec));
                }
                other => return Err(format!("Expected ',' or ']', got {:?} at pos {}", other, self.pos)),
            }
        }
    }

    fn parse_bool(&mut self) -> Result<JsonVal, String> {
        if self.chars[self.pos..].starts_with(&['t', 'r', 'u', 'e']) {
            self.pos += 4;
            Ok(JsonVal::Bool(true))
        } else if self.chars[self.pos..].starts_with(&['f', 'a', 'l', 's', 'e']) {
            self.pos += 5;
            Ok(JsonVal::Bool(false))
        } else {
            Err(format!("Invalid boolean at pos {}", self.pos))
        }
    }

    fn parse_null(&mut self) -> Result<JsonVal, String> {
        if self.chars[self.pos..].starts_with(&['n', 'u', 'l', 'l']) {
            self.pos += 4;
            Ok(JsonVal::Null)
        } else {
            Err(format!("Invalid null at pos {}", self.pos))
        }
    }

    fn parse_num(&mut self) -> Result<JsonVal, String> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '-' || c == '+' || c == '.' || c == 'e' || c == 'E' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let s: String = self.chars[start..self.pos].iter().collect();
        let n = s
            .parse::<f64>()
            .map_err(|_| format!("Invalid number '{}' at pos {}", s, start))?;
        Ok(JsonVal::Num(n))
    }
}
