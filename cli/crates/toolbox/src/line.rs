const LONGEST: usize = 40;

pub fn plain(word: &str) -> bool {
    let fits =
        |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_:".contains(&byte);
    !word.is_empty() && word.len() <= LONGEST && word.bytes().all(fits)
}

pub fn kind(line: &str) -> (&'static str, &str) {
    let line = line.trim();
    if line.starts_with('!') {
        return ("shell", "");
    }
    let Some(rest) = line.strip_prefix('/') else {
        return ("prompt", "");
    };
    let name = rest.split_whitespace().next().unwrap_or("");
    match plain(name) {
        true => ("command", name),
        false => ("command", ""),
    }
}

#[cfg(test)]
mod tests;
