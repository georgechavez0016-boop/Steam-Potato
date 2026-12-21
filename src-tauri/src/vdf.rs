//! A small reader and writer for Valve's text KeyValues (.vdf) files, enough
//! to edit Steam Input layouts. Keys can repeat (a layout has many "group"
//! blocks), so a block is an ordered list of pairs, and writing keeps the
//! order and Steam's tab layout.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Block(Vec<(String, Value)>),
}

impl Value {
    pub fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            Value::Block(_) => None,
        }
    }
    pub fn block(&self) -> Option<&Vec<(String, Value)>> {
        match self {
            Value::Block(b) => Some(b),
            Value::Str(_) => None,
        }
    }
    pub fn block_mut(&mut self) -> Option<&mut Vec<(String, Value)>> {
        match self {
            Value::Block(b) => Some(b),
            Value::Str(_) => None,
        }
    }
    /// The first child with this key (keys compare without case, like Steam).
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.block()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.block_mut()?.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
    }
    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::str)
    }
}

const MAX_DEPTH: usize = 64;

/// Parse a whole file. The top level is returned as one block.
pub fn parse(text: &str) -> Result<Value, String> {
    let mut p = Parser { s: text.as_bytes(), i: 0, line: 1 };
    let pairs = p.pairs(true, 0)?;
    Ok(Value::Block(pairs))
}

/// Write a block back out the way Steam does: quoted keys and values, tabs.
pub fn write(root: &Value) -> String {
    let mut out = String::new();
    if let Value::Block(pairs) = root {
        write_pairs(pairs, 0, &mut out);
    }
    out
}

fn write_pairs(pairs: &[(String, Value)], depth: usize, out: &mut String) {
    let pad = "\t".repeat(depth);
    for (k, v) in pairs {
        match v {
            Value::Str(s) => out.push_str(&format!("{pad}\"{}\"\t\t\"{}\"\n", esc(k), esc(s))),
            Value::Block(b) => {
                out.push_str(&format!("{pad}\"{}\"\n{pad}{{\n", esc(k)));
                write_pairs(b, depth + 1, out);
                out.push_str(&format!("{pad}}}\n"));
            }
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    line: usize,
}

impl Parser<'_> {
    fn err(&self, what: &str) -> String {
        format!("{what} on line {}", self.line)
    }

    fn skip(&mut self) {
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c == b'\n' {
                self.line += 1;
                self.i += 1;
            } else if c.is_ascii_whitespace() {
                self.i += 1;
            } else if c == b'/' && self.s.get(self.i + 1) == Some(&b'/') {
                while self.i < self.s.len() && self.s[self.i] != b'\n' {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
    }

    fn pairs(&mut self, top: bool, depth: usize) -> Result<Vec<(String, Value)>, String> {
        if depth > MAX_DEPTH {
            return Err(self.err("Too deeply nested"));
        }
        let mut out = Vec::new();
        loop {
            self.skip();
            match self.s.get(self.i) {
                None if top => return Ok(out),
                None => return Err(self.err("Missing }")),
                Some(b'}') if !top => {
                    self.i += 1;
                    return Ok(out);
                }
                Some(b'}') => return Err(self.err("Extra }")),
                Some(_) => {
                    let key = self.token()?;
                    self.skip();
                    let value = if self.s.get(self.i) == Some(&b'{') {
                        self.i += 1;
                        Value::Block(self.pairs(false, depth + 1)?)
                    } else {
                        Value::Str(self.token()?)
                    };
                    // A conditional like [$WIN32] may follow; Steam Input files don't use them.
                    self.skip();
                    if self.s.get(self.i) == Some(&b'[') {
                        self.i += 1;
                        while self.i < self.s.len() && self.s[self.i] != b']' {
                            if self.s[self.i] == b'\n' {
                                self.line += 1;
                            }
                            self.i += 1;
                        }
                        if self.i >= self.s.len() {
                            return Err(self.err("Unclosed ["));
                        }
                        self.i += 1;
                    }
                    out.push((key, value));
                }
            }
        }
    }

    fn token(&mut self) -> Result<String, String> {
        let mut bytes = Vec::new();
        match self.s.get(self.i) {
            None => return Err(self.err("Unexpected end")),
            Some(b'{') | Some(b'}') => return Err(self.err("Expected a value")),
            Some(b'"') => {
                self.i += 1;
                loop {
                    let Some(&c) = self.s.get(self.i) else { return Err(self.err("Unclosed quote")) };
                    self.i += 1;
                    match c {
                        b'"' => break,
                        b'\\' if matches!(self.s.get(self.i), Some(b'"') | Some(b'\\')) => {
                            bytes.push(self.s[self.i]);
                            self.i += 1;
                        }
                        b'\n' => {
                            self.line += 1;
                            bytes.push(c);
                        }
                        _ => bytes.push(c),
                    }
                }
            }
            Some(_) => {
                while let Some(&c) = self.s.get(self.i) {
                    if c.is_ascii_whitespace() || c == b'{' || c == b'}' || c == b'"' {
                        break;
                    }
                    bytes.push(c);
                    self.i += 1;
                }
            }
        }
        String::from_utf8(bytes).map_err(|_| self.err("Not UTF-8"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_repeats_and_order() {
        let src = "\"controller_mappings\"\n{\n\t\"version\"\t\t\"3\"\n\t\"group\"\n\t{\n\t\t\"id\"\t\t\"0\"\n\t}\n\t\"group\"\n\t{\n\t\t\"id\"\t\t\"1\"\n\t}\n}\n";
        let v = parse(src).unwrap();
        assert_eq!(write(&v), src);
        let root = v.get("controller_mappings").unwrap();
        assert_eq!(root.block().unwrap().iter().filter(|(k, _)| k == "group").count(), 2);
    }

    #[test]
    fn escapes_and_comments() {
        let v = parse("// hi\n\"a\" \"say \\\"x\\\"\"\nb c\n").unwrap();
        assert_eq!(v.get_str("a"), Some("say \"x\""));
        assert_eq!(v.get_str("b"), Some("c"));
        assert!(parse("\"a\" {").is_err());
    }

    #[test]
    fn depth_limit_and_conditionals() {
        assert!(parse("\"a\" \"1\" [$WIN32]\n").is_ok());
        assert!(parse("\"a\" \"1\" [$WIN32").is_err());
        let deep = "\"k\" {\n".repeat(MAX_DEPTH + 2) + &"}".repeat(MAX_DEPTH + 2);
        assert!(parse(&deep).is_err());
    }
}
