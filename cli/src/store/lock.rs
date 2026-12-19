use sdk::ports::Files;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WAIT: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(20);
const STALE_MS: u128 = 30_000;
const FREE: &str = "free ";

struct Held<'a> {
    files: &'a dyn Files,
    lock: String,
    token: String,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let text = self.files.read(&self.lock).unwrap_or_default();
        if owner(&text) != self.token {
            return;
        }
        let _ = match age(&self.token) < Some(STALE_MS / 2) {
            true => self.files.remove(&self.lock),
            false => freed(self.files, &self.lock, &self.token),
        };
    }
}

pub(crate) fn locked<T>(
    files: &dyn Files,
    path: &str,
    work: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let _held = taken(files, path, WAIT)?;
    work()
}

fn now_ms() -> u128 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis())
}

pub(super) fn token() -> String {
    let unique = RandomState::new().build_hasher().finish();
    format!("{}-{unique:016x}", now_ms())
}

fn owner(text: &str) -> &str {
    let freed: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix(FREE))
        .collect();
    let waiting =
        |line: &&str| !line.is_empty() && !line.starts_with(FREE) && !freed.contains(line);
    text.lines().find(waiting).unwrap_or_default()
}

fn age(token: &str) -> Option<u128> {
    let taken: Option<u128> = token.split('-').next().and_then(|ms| ms.parse().ok());
    taken.map(|taken| now_ms().saturating_sub(taken))
}

fn stale(token: &str) -> bool {
    age(token).is_none_or(|age| age > STALE_MS)
}

fn freed(files: &dyn Files, lock: &str, token: &str) -> Result<(), String> {
    files.append(lock, &format!("{FREE}{token}\n"))
}

fn taken<'a>(files: &'a dyn Files, path: &str, wait: Duration) -> Result<Held<'a>, String> {
    let lock = format!("{path}.lock");
    let token = token();
    let began = Instant::now();
    loop {
        let text = files.read(&lock).unwrap_or_default();
        let first = owner(&text);
        if first == token {
            return Ok(Held { files, lock, token });
        }
        if began.elapsed() > wait {
            let _ = freed(files, &lock, &token);
            return Err(format!(
                "{path} is being written by another session; try again, and delete {lock} if no other session is running"
            ));
        }
        if !text.lines().any(|line| line == token) {
            files.append(&lock, &format!("{token}\n"))?;
        } else if stale(first) {
            freed(files, &lock, first)?;
        } else {
            std::thread::sleep(PAUSE);
        }
    }
}

#[cfg(test)]
mod tests;
