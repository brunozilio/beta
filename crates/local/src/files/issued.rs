use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

const MOST: usize = 8192;

#[derive(Default)]
struct Issued {
    known: HashSet<PathBuf>,
    order: VecDeque<PathBuf>,
}

static ISSUED: LazyLock<Mutex<Issued>> = LazyLock::new(Mutex::default);

fn held() -> MutexGuard<'static, Issued> {
    ISSUED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn issue(real: &Path) {
    let mut issued = held();
    if !real.is_absolute() || !issued.known.insert(real.to_path_buf()) {
        return;
    }
    issued.order.push_back(real.to_path_buf());
    if issued.order.len() > MOST
        && let Some(oldest) = issued.order.pop_front()
    {
        issued.known.remove(&oldest);
    }
}

pub fn issued(path: &Path) -> bool {
    held().known.contains(path)
}

#[cfg(test)]
mod tests;
