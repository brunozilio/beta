use sdk::ports::Files;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WAIT: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(20);
const STALE_MS: u128 = 30_000;

struct Held<'a> {
    files: &'a dyn Files,
    lock: String,
    token: String,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        if owner(self.files, &self.lock) == self.token {
            let _ = self.files.remove(&self.lock);
        }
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

fn token() -> String {
    let unique = RandomState::new().build_hasher().finish();
    format!("{}-{unique:016x}", now_ms())
}

fn owner(files: &dyn Files, lock: &str) -> String {
    let text = files.read(lock).unwrap_or_default();
    text.lines().next().unwrap_or_default().to_string()
}

fn stale(first: &str) -> bool {
    let taken = first.split('-').next().and_then(|ms| ms.parse().ok());
    taken.is_none_or(|taken: u128| now_ms().saturating_sub(taken) > STALE_MS)
}

fn taken<'a>(files: &'a dyn Files, path: &str, wait: Duration) -> Result<Held<'a>, String> {
    let lock = format!("{path}.lock");
    let token = token();
    let began = Instant::now();
    loop {
        let text = files.read(&lock).unwrap_or_default();
        let first = text.lines().next().unwrap_or_default();
        if first == token {
            return Ok(Held { files, lock, token });
        }
        if began.elapsed() > wait {
            return Err(format!(
                "{path} is being written by another session; try again, and delete {lock} if no other session is running"
            ));
        }
        if !text.lines().any(|line| line == token) {
            files.append(&lock, &format!("{token}\n"))?;
        } else if stale(first) {
            let _ = files.remove(&lock);
        } else {
            std::thread::sleep(PAUSE);
        }
    }
}

#[cfg(test)]
mod tests;
