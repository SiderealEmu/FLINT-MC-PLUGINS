//! Just enough SNBT to change a book's pages, read a sign and find a number in an
//! entity's data.

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Numbers and bare words, as written.
    Raw(String),
    Text(String),
    List(Vec<Value>),
    /// `[I; 1, 2]`: the letter and its items.
    Array(char, Vec<Value>),
    Map(Vec<(String, Value)>),
}

impl Value {
    pub fn parse(s: &str) -> Option<Value> {
        let mut p = Parser { c: s.chars().collect(), i: 0, depth: 0 };
        let v = p.value()?;
        p.space();
        (p.i == p.c.len()).then_some(v)
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn set(&mut self, key: &str, v: Value) {
        if let Value::Map(m) = self {
            match m.iter_mut().find(|(k, _)| k == key) {
                Some(e) => e.1 = v,
                None => m.push((key.into(), v)),
            }
        }
    }

    pub fn list(&self) -> &[Value] {
        match self {
            Value::List(l) => l,
            _ => &[],
        }
    }

    /// The words of a string or a text component, without its style.
    pub fn text(&self) -> String {
        match self {
            Value::Text(s) | Value::Raw(s) => s.clone(),
            Value::List(l) => l.iter().map(Value::text).collect(),
            Value::Array(..) => String::new(),
            Value::Map(_) => {
                let mut s = self.get("text").or_else(|| self.get("raw")).or_else(|| self.get("")).map(Value::text).unwrap_or_default();
                if let Some(e) = self.get("extra") {
                    s += &e.text();
                }
                s
            }
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Raw(s) => match s.as_str() {
                "true" => Some(1.0),
                "false" => Some(0.0),
                _ => s.trim_end_matches(['b', 's', 'l', 'f', 'd', 'B', 'S', 'L', 'F', 'D']).parse().ok(),
            },
            _ => None,
        }
    }
}

/// A quoted SNBT string.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let join = |l: &[Value]| l.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
        match self {
            Value::Raw(s) => f.write_str(s),
            Value::Text(s) => f.write_str(&quote(s)),
            Value::List(l) => write!(f, "[{}]", join(l)),
            Value::Array(k, l) => write!(f, "[{k};{}]", join(l)),
            Value::Map(m) => write!(f, "{{{}}}", m.iter().map(|(k, v)| format!("{}:{v}", quote(k))).collect::<Vec<_>>().join(",")),
        }
    }
}

struct Parser {
    c: Vec<char>,
    i: usize,
    depth: u32,
}

impl Parser {
    fn space(&mut self) {
        while self.c.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.space();
        let ok = self.c.get(self.i) == Some(&c);
        self.i += ok as usize;
        ok
    }

    fn string(&mut self) -> Option<String> {
        let q = *self.c.get(self.i)?;
        self.i += 1;
        let mut out = String::new();
        loop {
            let c = *self.c.get(self.i)?;
            self.i += 1;
            if c == q {
                return Some(out);
            }
            if c != '\\' {
                out.push(c);
                continue;
            }
            let e = *self.c.get(self.i)?;
            self.i += 1;
            let digits = match e {
                'n' => { out.push('\n'); continue }
                't' => { out.push('\t'); continue }
                's' => { out.push(' '); continue }
                'x' => 2,
                'u' => 4,
                'U' => 8,
                e => { out.push(e); continue }
            };
            let h: String = self.c.get(self.i..self.i + digits)?.iter().collect();
            self.i += digits;
            out.push(char::from_u32(u32::from_str_radix(&h, 16).ok()?)?);
        }
    }

    fn word(&mut self) -> Option<String> {
        self.space();
        if matches!(self.c.get(self.i)?, '"' | '\'') {
            return self.string();
        }
        let from = self.i;
        while self.c.get(self.i).is_some_and(|c| !c.is_whitespace() && !"{}[]:,;\"'".contains(*c)) {
            self.i += 1;
        }
        (self.i > from).then(|| self.c[from..self.i].iter().collect())
    }

    fn items(&mut self) -> Option<Vec<Value>> {
        let mut l = Vec::new();
        while !self.eat(']') {
            l.push(self.value()?);
            if !self.eat(',') {
                return self.eat(']').then_some(l);
            }
        }
        Some(l)
    }

    fn value(&mut self) -> Option<Value> {
        self.depth += 1;
        if self.depth > 128 {
            return None;
        }
        self.space();
        let v = match *self.c.get(self.i)? {
            '{' => {
                self.i += 1;
                let mut m = Vec::new();
                while !self.eat('}') {
                    let k = self.word()?;
                    if !self.eat(':') {
                        return None;
                    }
                    m.push((k, self.value()?));
                    if !self.eat(',') {
                        if !self.eat('}') {
                            return None;
                        }
                        break;
                    }
                }
                Value::Map(m)
            }
            '[' => {
                self.i += 1;
                self.space();
                match (self.c.get(self.i), self.c.get(self.i + 1)) {
                    (Some(&k @ ('B' | 'I' | 'L')), Some(';')) => {
                        self.i += 2;
                        Value::Array(k, self.items()?)
                    }
                    _ => Value::List(self.items()?),
                }
            }
            '"' | '\'' => Value::Text(self.string()?),
            _ => Value::Raw(self.word()?),
        };
        self.depth -= 1;
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let v = Value::parse(r#"{"minecraft:custom_data":{quest:3b,l:[1,2.5f],a:[I;1,2],s:'it\'s "x"',u:"\u00e9"}, e:{},}"#).unwrap();
        let d = v.get("minecraft:custom_data").unwrap();
        assert_eq!(d.get("quest").unwrap().number(), Some(3.0));
        assert_eq!(d.get("s").unwrap().text(), "it's \"x\"");
        assert_eq!(d.get("u").unwrap().text(), "é");
        assert_eq!(Value::parse(&v.to_string()).unwrap(), v);
        for bad in ["{", "{a}", "[1", "\"x", "{a:1}x", ""] {
            assert!(Value::parse(bad).is_none(), "{bad}");
        }
        assert!(Value::parse(&"[".repeat(5000)).is_none());
    }

    #[test]
    fn components() {
        assert_eq!(Value::parse(r#"{text:"a",extra:["b",{text:"c",color:"red"}]}"#).unwrap().text(), "abc");
    }
}
