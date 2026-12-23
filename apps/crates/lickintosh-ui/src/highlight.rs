#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Plain,
    Keyword,
    Text,
    Comment,
    Number,
}

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "case", "catch", "class", "const", "continue", "def", "defer", "do", "elif", "else", "end", "enum", "export", "extension", "false", "fn", "for", "from", "func", "function", "guard", "if", "impl", "import", "in", "let", "loop", "match", "mod", "mut", "new", "nil", "none", "null", "package", "private", "property", "protocol", "pub", "public", "return", "self", "set", "static", "struct", "super", "switch", "then", "this", "throw", "trait", "true", "try", "type", "use", "var", "where", "while", "yield",
];

pub fn is_code(extension: &str) -> bool {
    matches!(extension, "rs" | "py" | "js" | "ts" | "jsx" | "tsx" | "c" | "h" | "cpp" | "hpp" | "go" | "java" | "kt" | "swift" | "sh" | "fish" | "bash" | "toml" | "yaml" | "yml" | "json" | "qml" | "lua" | "css" | "html" | "conf")
}

fn comment_prefix(extension: &str) -> &'static str {
    match extension {
        "py" | "sh" | "fish" | "bash" | "toml" | "yaml" | "yml" | "conf" => "#",
        "lua" => "--",
        "json" | "html" | "css" => "",
        _ => "//",
    }
}

pub fn spans(line: &str, extension: &str) -> Vec<(Token, String)> {
    let mut out: Vec<(Token, String)> = Vec::new();
    let mut push = |token: Token, text: &str| {
        if text.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((t, s)) if *t == token => s.push_str(text),
            _ => out.push((token, text.to_string())),
        }
    };
    let comment = comment_prefix(extension);
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let length = if !comment.is_empty() && rest.starts_with(comment) {
            push(Token::Comment, rest);
            rest.len()
        } else if c == '"' || (c == '\'' && extension != "rs") {
            let mut escaped = false;
            let end = rest.char_indices().skip(1).find(|&(_, d)| {
                let closing = d == c && !escaped;
                escaped = d == '\\' && !escaped;
                closing
            });
            let n = end.map(|(i, _)| i + 1).unwrap_or(rest.len());
            push(Token::Text, &rest[..n]);
            n
        } else if c.is_alphanumeric() || c == '_' {
            let n = rest.find(|d: char| !(d.is_alphanumeric() || d == '_')).unwrap_or(rest.len());
            let word = &rest[..n];
            let token = if c.is_ascii_digit() {
                Token::Number
            } else if KEYWORDS.contains(&word) {
                Token::Keyword
            } else {
                Token::Plain
            };
            push(token, word);
            n
        } else {
            push(Token::Plain, &rest[..c.len_utf8()]);
            c.len_utf8()
        };
        rest = &rest[length..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_keywords_strings_and_comments() {
        let s = spans("let a = \"x // y\"; // z", "rs");
        assert_eq!(s[0], (Token::Keyword, "let".into()));
        assert!(s.contains(&(Token::Text, "\"x // y\"".into())));
        assert_eq!(s.last().unwrap(), &(Token::Comment, "// z".into()));
    }
}
