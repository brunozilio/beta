use sdk::ports::Random as _;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

const TOKEN: usize = 16;

pub fn keep(text: &str) -> Option<String> {
    let token = crate::random::Random.token(TOKEN);
    if token.is_empty() {
        return None;
    }
    let name = format!("{}-output-{token}.log", sys::brand::name());
    let path = std::env::temp_dir().join(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .ok()?;
    file.write_all(text.as_bytes()).ok()?;
    Some(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
