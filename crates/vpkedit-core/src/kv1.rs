#[derive(Debug, Clone)]
pub struct KV1 {
    pub key: String,
    pub value: String,
    pub children: Vec<KV1>,
}

impl KV1 {
    pub fn parse(input: &str) -> Self {
        let tokens = tokenize(input);
        let mut idx = 0;
        let mut root = KV1 {
            key: String::new(),
            value: String::new(),
            children: Vec::new(),
        };
        while idx < tokens.len() {
            if let Some(child) = parse_node(&tokens, &mut idx) {
                root.children.push(child);
            } else {
                idx += 1;
            }
        }
        root
    }

    pub fn get(&self, key: &str) -> Option<&KV1> {
        self.children.iter().find(|c| c.key.eq_ignore_ascii_case(key))
    }

    pub fn find_value(&self, key: &str) -> Option<&str> {
        for child in &self.children {
            if child.key.eq_ignore_ascii_case(key) && child.children.is_empty() {
                return Some(child.value.as_str());
            }
            if let Some(found) = child.find_value(key) {
                return Some(found);
            }
        }
        None
    }

    pub fn get_bool(&self, key: &str) -> bool {
        self.get(key)
            .map(|c| {
                let v = c.value.trim();
                v == "1" || v.eq_ignore_ascii_case("true")
            })
            .unwrap_or(false)
    }

    pub fn get_f32(&self, key: &str) -> Option<f32> {
        self.get(key).and_then(|c| c.value.trim().parse::<f32>().ok())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    LBrace,
    RBrace,
    Str(String),
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '{' {
            out.push(Token::LBrace);
            i += 1;
            continue;
        }
        if c == '}' {
            out.push(Token::RBrace);
            i += 1;
            continue;
        }
        if c == '"' {
            i += 1;
            let mut s = String::new();
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    match next {
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        // Keep Valve VMT/VDF path backslashes like "\the_worker" or "\normal" literal
                        other => {
                            s.push('\\');
                            s.push(other);
                        }
                    }
                    i += 2;
                } else {
                    s.push(chars[i]);
                    i += 1;
                }
            }
            if i < chars.len() && chars[i] == '"' {
                i += 1;
            }
            out.push(Token::Str(s));
            continue;
        }
        // Conditional tag like [$WIN32] - skip
        if c == '[' {
            while i < chars.len() && chars[i] != ']' {
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            continue;
        }
        // Unquoted string
        let mut s = String::new();
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '{'
            && chars[i] != '}'
            && chars[i] != '"'
        {
            s.push(chars[i]);
            i += 1;
        }
        if !s.is_empty() {
            out.push(Token::Str(s));
        }
    }
    out
}

fn parse_node(tokens: &[Token], idx: &mut usize) -> Option<KV1> {
    let key = match tokens.get(*idx) {
        Some(Token::Str(s)) => {
            *idx += 1;
            s.clone()
        }
        _ => return None,
    };
    match tokens.get(*idx) {
        Some(Token::LBrace) => {
            *idx += 1;
            let mut children = Vec::new();
            while *idx < tokens.len() {
                if matches!(tokens.get(*idx), Some(Token::RBrace)) {
                    *idx += 1;
                    break;
                }
                if let Some(child) = parse_node(tokens, idx) {
                    children.push(child);
                } else {
                    *idx += 1;
                }
            }
            Some(KV1 {
                key,
                value: String::new(),
                children,
            })
        }
        Some(Token::Str(val)) => {
            *idx += 1;
            Some(KV1 {
                key,
                value: val.clone(),
                children: Vec::new(),
            })
        }
        _ => Some(KV1 {
            key,
            value: String::new(),
            children: Vec::new(),
        }),
    }
}
