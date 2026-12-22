const TOLD: [&str; 7] = [
    "system", "getline", "close", "ARG", "ENVIRON", "PROCINFO", "@",
];

pub fn sed(words: &[&str]) -> bool {
    let mut quiet = false;
    let mut script = false;
    for word in words {
        match *word {
            "-n" | "--quiet" | "--silent" => quiet = true,
            "-E" | "-r" => {}
            flag if flag.starts_with('-') => return false,
            text if !script => {
                if !printing(text) {
                    return false;
                }
                script = true;
            }
            _ => {}
        }
    }
    quiet && script
}

fn printing(script: &str) -> bool {
    let mut rest = script.trim();
    loop {
        let Some(after) = printed(rest) else {
            return false;
        };
        rest = after.trim_start();
        if rest.is_empty() {
            return true;
        }
        let Some(next) = rest.strip_prefix(';') else {
            return false;
        };
        rest = next.trim_start();
    }
}

fn printed(part: &str) -> Option<&str> {
    let first = address(part)?;
    let ended = match first.strip_prefix(',') {
        Some(second) => address(second.strip_prefix('+').unwrap_or(second))?,
        None => first,
    };
    ended
        .trim_start()
        .strip_prefix(['p', 'q'])
        .filter(|_| ended.len() < part.len())
}

fn address(text: &str) -> Option<&str> {
    if let Some(after) = text.strip_prefix('$') {
        return Some(after);
    }
    if let Some(pattern) = text.strip_prefix('/') {
        let mut escaped = false;
        let ends = |c: char| {
            let end = c == '/' && !escaped;
            escaped = c == '\\' && !escaped;
            end
        };
        return pattern.find(ends).map(|at| &pattern[at + 1..]);
    }
    let after = text.trim_start_matches(|c: char| c.is_ascii_digit());
    (after.len() < text.len()).then_some(after)
}

pub fn awk(words: &[&str]) -> bool {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        at += match *word {
            "-F" | "-v" => 2,
            flag if flag.starts_with("-F") => 1,
            flag if flag.starts_with('-') => return false,
            program => return silent(program),
        };
    }
    false
}

fn silent(program: &str) -> bool {
    let bare = program.replace("||", "").replace(">=", "");
    !bare.contains(['|', '>']) && !TOLD.iter().any(|name| bare.contains(name))
}
