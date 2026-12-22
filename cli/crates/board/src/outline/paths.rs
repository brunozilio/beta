const KINDS: [&str; 40] = [
    "rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "go", "java", "kt", "cs", "rb", "php",
    "swift", "md", "json", "toml", "yaml", "yml", "sql", "css", "scss", "html", "sh", "mjml",
    "proto", "xml", "txt", "lock", "c", "h", "cpp", "hpp", "vue", "svelte", "gradle", "tsv", "env",
    "graphql",
];

fn is(word: &str) -> bool {
    let word = word.trim_matches(|each: char| "`'\"(),;".contains(each));
    let word = word.trim_start_matches("./");
    let word = word.split_once("#L").map_or(word, |(path, _)| path);
    let word = word.trim_end_matches(|each: char| each.is_ascii_digit() || each == ':');
    let bad = word.is_empty() || word.starts_with('-') || word.contains("://");
    if bad || word.contains(|each: char| each.is_whitespace() || "<>=*{}[]$".contains(each)) {
        return false;
    }
    let last = word.rsplit('/').next().unwrap_or(word);
    let Some((_, kind)) = last.rsplit_once('.') else {
        return false;
    };
    let plain = !kind.is_empty()
        && kind.len() <= 8
        && kind.bytes().all(|each| each.is_ascii_alphanumeric());
    plain && (KINDS.contains(&kind.to_lowercase().as_str()) || word.contains('/'))
}

pub fn led(text: &str) -> bool {
    let quoted = text.strip_prefix('`').and_then(|rest| rest.split_once('`'));
    let word = quoted.map(|(word, _)| word);
    is(word
        .or_else(|| text.split_whitespace().next())
        .unwrap_or(""))
}
