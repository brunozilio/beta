use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    String,
    Number,
    Comment,
    Function,
    Type,
    Constant,
}

pub type Span = (Range<usize>, Kind);

pub struct Lang {
    keywords: &'static [&'static str],
    types: &'static [&'static str],
    line_comments: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    quotes: &'static [&'static str],
    multiline: &'static [&'static str],
    dialect: Dialect,
    any_case: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialect {
    Plain,
    Rust,
    Markup,
    Keys,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    close: Option<&'static str>,
    comment: bool,
    raw: bool,
}

const RAW_CLOSERS: [&str; 4] = ["\"", "\"#", "\"##", "\"###"];

const RUST: Lang = Lang {
    keywords: &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait",
        "true", "type", "unsafe", "use", "where", "while",
    ],
    types: &[
        "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str", "u8",
        "u16", "u32", "u64", "u128", "usize",
    ],
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    quotes: &["\""],
    multiline: &["\""],
    dialect: Dialect::Rust,
    any_case: false,
};

const SCRIPT: Lang = Lang {
    keywords: &[
        "abstract",
        "as",
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "declare",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "false",
        "finally",
        "for",
        "from",
        "function",
        "get",
        "if",
        "implements",
        "import",
        "in",
        "instanceof",
        "interface",
        "keyof",
        "let",
        "new",
        "null",
        "of",
        "private",
        "protected",
        "public",
        "readonly",
        "return",
        "satisfies",
        "set",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "type",
        "typeof",
        "undefined",
        "var",
        "void",
        "while",
        "yield",
    ],
    types: &[
        "any", "bigint", "boolean", "never", "number", "object", "string", "symbol", "unknown",
    ],
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    quotes: &["`", "\"", "'"],
    multiline: &["`"],
    dialect: Dialect::Plain,
    any_case: false,
};

const PYTHON: Lang = Lang {
    keywords: &[
        "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
        "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
        "if", "import", "in", "is", "lambda", "match", "nonlocal", "not", "or", "pass", "raise",
        "return", "self", "try", "while", "with", "yield",
    ],
    types: &[
        "bool", "bytes", "dict", "float", "int", "list", "object", "set", "str", "tuple",
    ],
    line_comments: &["#"],
    block: None,
    quotes: &["\"\"\"", "'''", "\"", "'"],
    multiline: &["\"\"\"", "'''"],
    dialect: Dialect::Plain,
    any_case: false,
};

const GO: Lang = Lang {
    keywords: &[
        "break",
        "case",
        "chan",
        "const",
        "continue",
        "default",
        "defer",
        "else",
        "fallthrough",
        "false",
        "for",
        "func",
        "go",
        "goto",
        "if",
        "import",
        "interface",
        "iota",
        "map",
        "nil",
        "package",
        "range",
        "return",
        "select",
        "struct",
        "switch",
        "true",
        "type",
        "var",
    ],
    types: &[
        "any",
        "bool",
        "byte",
        "complex128",
        "error",
        "float32",
        "float64",
        "int",
        "int16",
        "int32",
        "int64",
        "int8",
        "rune",
        "string",
        "uint",
        "uint16",
        "uint32",
        "uint64",
        "uint8",
        "uintptr",
    ],
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    quotes: &["`", "\"", "'"],
    multiline: &["`"],
    dialect: Dialect::Plain,
    any_case: false,
};

const C_FAMILY: Lang = Lang {
    keywords: &[
        "abstract",
        "auto",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "constexpr",
        "continue",
        "data",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "extends",
        "extern",
        "false",
        "final",
        "finally",
        "for",
        "fun",
        "func",
        "goto",
        "guard",
        "if",
        "implements",
        "import",
        "in",
        "inline",
        "interface",
        "internal",
        "is",
        "let",
        "namespace",
        "new",
        "nil",
        "null",
        "nullptr",
        "object",
        "operator",
        "override",
        "package",
        "private",
        "protected",
        "public",
        "return",
        "sealed",
        "self",
        "sizeof",
        "static",
        "struct",
        "super",
        "switch",
        "template",
        "this",
        "throw",
        "throws",
        "true",
        "try",
        "typedef",
        "typename",
        "union",
        "using",
        "val",
        "var",
        "virtual",
        "void",
        "volatile",
        "when",
        "where",
        "while",
    ],
    types: &[
        "bool", "boolean", "byte", "char", "double", "float", "int", "long", "short", "signed",
        "size_t", "string", "uint", "unsigned",
    ],
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    quotes: &["\"\"\"", "\"", "'"],
    multiline: &["\"\"\""],
    dialect: Dialect::Plain,
    any_case: false,
};

const RUBY: Lang = Lang {
    keywords: &[
        "alias", "and", "begin", "break", "case", "class", "def", "do", "else", "elsif", "end",
        "ensure", "false", "for", "if", "in", "module", "next", "nil", "not", "or", "require",
        "rescue", "retry", "return", "self", "super", "then", "true", "unless", "until", "when",
        "while", "yield",
    ],
    types: &[],
    line_comments: &["#"],
    block: None,
    quotes: &["\"", "'"],
    multiline: &[],
    dialect: Dialect::Plain,
    any_case: false,
};

const SHELL: Lang = Lang {
    keywords: &[
        "case", "do", "done", "elif", "else", "esac", "exit", "export", "fi", "for", "function",
        "if", "in", "local", "return", "set", "then", "until", "while",
    ],
    types: &[],
    line_comments: &["#"],
    block: None,
    quotes: &["\"", "'"],
    multiline: &["\"", "'"],
    dialect: Dialect::Plain,
    any_case: false,
};

const CONFIG: Lang = Lang {
    keywords: &["false", "no", "null", "true", "yes"],
    types: &[],
    line_comments: &["#", ";"],
    block: None,
    quotes: &["\"\"\"", "\"", "'"],
    multiline: &["\"\"\""],
    dialect: Dialect::Keys,
    any_case: false,
};

const JSON: Lang = Lang {
    keywords: &["false", "null", "true"],
    types: &[],
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    quotes: &["\""],
    multiline: &[],
    dialect: Dialect::Keys,
    any_case: false,
};

const CSS: Lang = Lang {
    keywords: &["important", "inherit", "initial", "none", "unset"],
    types: &[],
    line_comments: &[],
    block: Some(("/*", "*/")),
    quotes: &["\"", "'"],
    multiline: &[],
    dialect: Dialect::Plain,
    any_case: false,
};

const MARKUP: Lang = Lang {
    keywords: &[],
    types: &[],
    line_comments: &[],
    block: Some(("<!--", "-->")),
    quotes: &["\"", "'"],
    multiline: &[],
    dialect: Dialect::Markup,
    any_case: false,
};

const SQL: Lang = Lang {
    keywords: &[
        "add",
        "all",
        "alter",
        "and",
        "as",
        "asc",
        "begin",
        "by",
        "case",
        "commit",
        "create",
        "default",
        "delete",
        "desc",
        "distinct",
        "drop",
        "else",
        "end",
        "exists",
        "foreign",
        "from",
        "group",
        "having",
        "if",
        "in",
        "index",
        "inner",
        "insert",
        "into",
        "is",
        "join",
        "key",
        "left",
        "like",
        "limit",
        "not",
        "null",
        "on",
        "or",
        "order",
        "primary",
        "references",
        "returning",
        "right",
        "select",
        "set",
        "table",
        "then",
        "union",
        "unique",
        "update",
        "values",
        "when",
        "where",
        "with",
    ],
    types: &[
        "bigint",
        "boolean",
        "date",
        "integer",
        "int",
        "numeric",
        "real",
        "serial",
        "text",
        "timestamp",
        "uuid",
        "varchar",
    ],
    line_comments: &["--"],
    block: Some(("/*", "*/")),
    quotes: &["'", "\""],
    multiline: &["'"],
    dialect: Dialect::Plain,
    any_case: true,
};

const LUA: Lang = Lang {
    keywords: &[
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if",
        "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
    ],
    types: &[],
    line_comments: &["--"],
    block: None,
    quotes: &["\"", "'"],
    multiline: &[],
    dialect: Dialect::Plain,
    any_case: false,
};

pub fn language(path: &str) -> Option<&'static Lang> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let extension = name.rsplit_once('.').map_or(name, |(_, ext)| ext);
    Some(match extension.to_ascii_lowercase().as_str() {
        "rs" => &RUST,
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => &SCRIPT,
        "py" | "pyi" => &PYTHON,
        "go" => &GO,
        "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "java" | "kt" | "kts" | "cs"
        | "swift" | "scala" | "dart" | "m" | "mm" | "php" | "zig" => &C_FAMILY,
        "rb" | "rake" | "gemspec" => &RUBY,
        "sh" | "bash" | "zsh" | "fish" | "makefile" | "mk" | "dockerfile" => &SHELL,
        "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" | "env" | "properties" => &CONFIG,
        "json" | "jsonc" | "jsonl" => &JSON,
        "css" | "scss" | "less" => &CSS,
        "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => &MARKUP,
        "sql" => &SQL,
        "lua" => &LUA,
        _ => return None,
    })
}

pub fn spans(lang: &Lang, line: &str, state: &mut State) -> Vec<Span> {
    let mut out = Vec::new();
    let mut at = resume(line, state, &mut out);
    while at < line.len() {
        at = token(lang, line, at, state, &mut out);
    }
    out
}

fn resume(line: &str, state: &mut State, out: &mut Vec<Span>) -> usize {
    let Some(close) = state.close else {
        return 0;
    };
    let kind = if state.comment {
        Kind::Comment
    } else {
        Kind::String
    };
    let end = closing(line, 0, close, !state.comment && !state.raw);
    out.push((0..end.unwrap_or(line.len()), kind));
    match end {
        Some(end) => {
            *state = State::default();
            end
        }
        None => line.len(),
    }
}

fn token(lang: &Lang, line: &str, at: usize, state: &mut State, out: &mut Vec<Span>) -> usize {
    let rest = &line[at..];
    let Some(c) = rest.chars().next() else {
        return line.len();
    };
    if lang.line_comments.iter().any(|mark| rest.starts_with(mark)) {
        out.push((at..line.len(), Kind::Comment));
        return line.len();
    }
    if let Some((open, close)) = lang.block.filter(|(open, _)| rest.starts_with(open)) {
        return delimited(
            line,
            at..at + open.len(),
            close,
            Kind::Comment,
            true,
            state,
            out,
        );
    }
    if let Some(end) = special(lang, line, at, state, out) {
        return end;
    }
    if let Some(quote) = lang.quotes.iter().find(|quote| rest.starts_with(*quote)) {
        let spans_lines = lang.multiline.contains(quote);
        let open = at..at + quote.len();
        let end = delimited(line, open, quote, Kind::String, spans_lines, state, out);
        let key = lang.dialect == Dialect::Keys && line[end..].trim_start().starts_with(':');
        if let Some(last) = out.last_mut().filter(|_| key) {
            last.1 = Kind::Function;
        }
        return end;
    }
    if c.is_ascii_digit() {
        let end = at + run(rest, |c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
        out.push((at..end, Kind::Number));
        return end;
    }
    if c.is_alphabetic() || c == '_' || c == '$' {
        return word(lang, line, at, out);
    }
    at + c.len_utf8()
}

fn delimited(
    line: &str,
    open: Range<usize>,
    close: &'static str,
    kind: Kind,
    spans_lines: bool,
    state: &mut State,
    out: &mut Vec<Span>,
) -> usize {
    let end = closing(line, open.end, close, kind == Kind::String);
    let stop = end.unwrap_or(line.len());
    out.push((open.start..stop, kind));
    if end.is_none() && spans_lines {
        *state = State {
            close: Some(close),
            comment: kind == Kind::Comment,
            raw: false,
        };
    }
    end.unwrap_or(line.len())
}

fn closing(line: &str, from: usize, close: &str, escapes: bool) -> Option<usize> {
    let mut at = from;
    while at < line.len() {
        let rest = &line[at..];
        if rest.starts_with(close) {
            return Some(at + close.len());
        }
        let skip = if escapes && rest.starts_with('\\') {
            2
        } else {
            1
        };
        at += rest.chars().take(skip).map(char::len_utf8).sum::<usize>();
    }
    None
}

fn special(
    lang: &Lang,
    line: &str,
    at: usize,
    state: &mut State,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let rest = &line[at..];
    let c = rest.chars().next()?;
    match lang.dialect {
        Dialect::Rust if c == '\'' => Some(quote_or_lifetime(line, at, out)),
        Dialect::Rust if c == '#' => attribute(line, at, out),
        Dialect::Rust if c == 'r' || c == 'b' => raw_string(line, at, state, out),
        Dialect::Markup if c == '<' => tag(line, at, out),
        _ if c == '@' => annotation(line, at, out),
        _ => None,
    }
}

fn raw_string(line: &str, at: usize, state: &mut State, out: &mut Vec<Span>) -> Option<usize> {
    let rest = &line[at..];
    let after_b = rest.strip_prefix('b').unwrap_or(rest);
    let hashes_on = after_b.strip_prefix('r')?;
    let hashes = hashes_on.len() - hashes_on.trim_start_matches('#').len();
    let body = hashes_on[hashes..].strip_prefix('"')?;
    let close = RAW_CLOSERS.get(hashes)?;
    let open_end = line.len() - body.len();
    let end = closing(line, open_end, close, false);
    out.push((at..end.unwrap_or(line.len()), Kind::String));
    if end.is_none() {
        *state = State {
            close: Some(close),
            comment: false,
            raw: true,
        };
    }
    Some(end.unwrap_or(line.len()))
}

fn attribute(line: &str, at: usize, out: &mut Vec<Span>) -> Option<usize> {
    let rest = &line[at..];
    let open = if rest.starts_with("#![") { 3 } else { 2 };
    if !rest.starts_with("#[") && open == 2 {
        return None;
    }
    let mut depth = 0usize;
    let mut end = line.len();
    for (offset, c) in rest.char_indices().skip(open - 1) {
        match c {
            '[' => depth += 1,
            ']' if depth <= 1 => {
                end = at + offset + 1;
                break;
            }
            ']' => depth -= 1,
            _ => {}
        }
    }
    out.push((at..end, Kind::Constant));
    Some(end)
}

fn tag(line: &str, at: usize, out: &mut Vec<Span>) -> Option<usize> {
    let rest = &line[at + 1..];
    let start = at + 1 + usize::from(rest.starts_with('/'));
    let name = run(&line[start..], |c| {
        c.is_alphanumeric() || matches!(c, '-' | ':' | '.')
    });
    let first = line[start..].chars().next()?;
    if name == 0 || !first.is_alphabetic() {
        return None;
    }
    out.push((start..start + name, Kind::Keyword));
    Some(start + name)
}

fn annotation(line: &str, at: usize, out: &mut Vec<Span>) -> Option<usize> {
    let rest = &line[at + 1..];
    if !rest.chars().next()?.is_alphabetic() {
        return None;
    }
    let end = at + 1 + run(rest, |c| c.is_alphanumeric() || c == '_' || c == '.');
    out.push((at..end, Kind::Constant));
    Some(end)
}

fn quote_or_lifetime(line: &str, at: usize, out: &mut Vec<Span>) -> usize {
    let rest = &line[at..];
    let mut chars = rest.chars().skip(1);
    let first = chars.next();
    let char_literal = first == Some('\\') || chars.next() == Some('\'');
    if char_literal {
        let end = closing(line, at + 1, "'", true).unwrap_or(line.len());
        out.push((at..end, Kind::String));
        return end;
    }
    let end = at + 1 + run(&rest[1..], |c| c.is_alphanumeric() || c == '_');
    out.push((at..end, Kind::Type));
    end
}

fn word(lang: &Lang, line: &str, at: usize, out: &mut Vec<Span>) -> usize {
    let rest = &line[at..];
    let end = at + run(rest, |c| c.is_alphanumeric() || c == '_' || c == '$');
    let name = &line[at..end];
    let after = line[end..].trim_start();
    if let Some(kind) = classify(lang, name, after, &line[end..]) {
        out.push((at..end, kind));
    }
    end
}

fn classify(lang: &Lang, name: &str, after: &str, next: &str) -> Option<Kind> {
    let listed = |list: &[&str]| {
        list.iter().any(|item| match lang.any_case {
            true => item.eq_ignore_ascii_case(name),
            false => *item == name,
        })
    };
    let first = name.chars().next()?;
    let upper = name
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let key = (after.starts_with(':') && !after.starts_with("::")) || after.starts_with('=');
    if lang.dialect == Dialect::Markup {
        return after.starts_with('=').then_some(Kind::Function);
    }
    if lang.dialect == Dialect::Keys && key && !after.starts_with("==") {
        return Some(Kind::Function);
    }
    if listed(lang.keywords) {
        Some(Kind::Keyword)
    } else if lang.dialect == Dialect::Rust && next.starts_with('!') && !next.starts_with("!=") {
        Some(Kind::Constant)
    } else if after.starts_with('(') {
        Some(Kind::Function)
    } else if upper && name.chars().count() > 1 && first.is_ascii_uppercase() {
        Some(Kind::Constant)
    } else if first.is_uppercase() || listed(lang.types) {
        Some(Kind::Type)
    } else {
        None
    }
}

fn run(text: &str, keep: impl Fn(char) -> bool) -> usize {
    text.chars()
        .take_while(|c| keep(*c))
        .map(char::len_utf8)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::{Kind, State, language, spans};

    fn kinds(path: &str, lines: &[&str]) -> Vec<Vec<(String, Kind)>> {
        let lang = language(path).unwrap();
        let mut state = State::default();
        lines
            .iter()
            .map(|line| {
                spans(lang, line, &mut state)
                    .into_iter()
                    .map(|(range, kind)| (line[range].to_string(), kind))
                    .collect()
            })
            .collect()
    }

    fn pairs(items: &[(&str, Kind)]) -> Vec<(String, Kind)> {
        items
            .iter()
            .map(|(text, kind)| (text.to_string(), *kind))
            .collect()
    }

    #[test]
    fn rust_tokens_get_their_kinds() {
        let lines = kinds("a/b.rs", &["let x: u8 = parse(\"a\\\"b\", 42); // done"]);
        assert_eq!(
            lines[0],
            pairs(&[
                ("let", Kind::Keyword),
                ("u8", Kind::Type),
                ("parse", Kind::Function),
                ("\"a\\\"b\"", Kind::String),
                ("42", Kind::Number),
                ("// done", Kind::Comment),
            ])
        );
    }

    #[test]
    fn rust_tells_lifetimes_from_chars_and_macros_from_calls() {
        let lines = kinds("x.rs", &["fn f<'a>(c: char) -> Vec<&'a str> { vec!['x'] }"]);
        assert_eq!(
            lines[0],
            pairs(&[
                ("fn", Kind::Keyword),
                ("'a", Kind::Type),
                ("char", Kind::Type),
                ("Vec", Kind::Type),
                ("'a", Kind::Type),
                ("str", Kind::Type),
                ("vec", Kind::Constant),
                ("'x'", Kind::String),
            ])
        );
    }

    #[test]
    fn block_comments_and_template_strings_carry_across_lines() {
        let lines = kinds("a.ts", &["/* one", "two */ const a = `x", "y` + 1"]);
        assert_eq!(lines[0], pairs(&[("/* one", Kind::Comment)]));
        assert_eq!(
            lines[1],
            pairs(&[
                ("two */", Kind::Comment),
                ("const", Kind::Keyword),
                ("`x", Kind::String),
            ])
        );
        assert_eq!(
            lines[2],
            pairs(&[("y`", Kind::String), ("1", Kind::Number)])
        );
    }

    #[test]
    fn rust_raw_strings_and_attributes_are_whole_tokens() {
        let lines = kinds(
            "x.rs",
            &[
                "#[derive(Debug)] let s = r#\"a \"quoted\" b\"#;",
                "let t = r\"one",
                "two\";",
            ],
        );
        assert_eq!(
            lines[0],
            pairs(&[
                ("#[derive(Debug)]", Kind::Constant),
                ("let", Kind::Keyword),
                ("r#\"a \"quoted\" b\"#", Kind::String),
            ])
        );
        assert_eq!(lines[1][1], ("r\"one".to_string(), Kind::String));
        assert_eq!(lines[2][0], ("two\"".to_string(), Kind::String));
    }

    #[test]
    fn markup_tags_and_attributes_are_coloured_but_text_is_not() {
        let lines = kinds("a.html", &["<div class=\"x\">Hello World</div>"]);
        assert_eq!(
            lines[0],
            pairs(&[
                ("div", Kind::Keyword),
                ("class", Kind::Function),
                ("\"x\"", Kind::String),
                ("div", Kind::Keyword),
            ])
        );
    }

    #[test]
    fn config_keys_and_decorators_stand_out() {
        let json = kinds("a.json", &["{\"name\": \"x\", \"on\": true}"]);
        assert_eq!(
            json[0],
            pairs(&[
                ("\"name\"", Kind::Function),
                ("\"x\"", Kind::String),
                ("\"on\"", Kind::Function),
                ("true", Kind::Keyword),
            ])
        );
        let toml = kinds("a.toml", &["name = \"x\""]);
        assert_eq!(toml[0][0], ("name".to_string(), Kind::Function));
        let python = kinds("a.py", &["@app.route"]);
        assert_eq!(python[0][0], ("@app.route".to_string(), Kind::Constant));
    }

    #[test]
    fn sql_keywords_match_in_any_case_and_unknown_files_have_no_language() {
        let lines = kinds("q.sql", &["SELECT id FROM t -- all"]);
        assert_eq!(lines[0][0], ("SELECT".to_string(), Kind::Keyword));
        assert_eq!(lines[0][2], ("-- all".to_string(), Kind::Comment));
        assert!(language("notes.txt").is_none());
    }
}
