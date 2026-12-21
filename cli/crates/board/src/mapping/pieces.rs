use encoding::sha256::sha256_hex;

const HEAD: &str = "diff --git ";
const PRINT: usize = 16;

fn named(line: &str) -> String {
    match line.find(" b/") {
        Some(at) => line[at + 3..].to_string(),
        None => line.get(HEAD.len()..).unwrap_or("").to_string(),
    }
}

pub fn pieces(diff: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in diff.split_inclusive('\n') {
        if line.starts_with(HEAD) {
            found.push((named(line.trim_end_matches('\n')), String::new()));
        }
        if let Some((_, text)) = found.last_mut() {
            text.push_str(line);
        }
    }
    let print = |(path, text): (String, String)| {
        let mut hex = sha256_hex(text.trim_end_matches('\n').as_bytes());
        hex.truncate(PRINT);
        (path, hex)
    };
    found.into_iter().map(print).collect()
}
