use super::args::resolve;
use sdk::ToolCtx;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

const MOST: usize = 4096;

static JUDGED: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

fn held() -> MutexGuard<'static, HashMap<String, String>> {
    JUDGED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn keep(asked: String, real: &str) {
    let mut judged = held();
    if judged.len() >= MOST && !judged.contains_key(&asked) {
        judged.clear();
    }
    judged.insert(asked, real.to_string());
}

pub fn declared(ctx: &ToolCtx, paths: &[String]) -> Vec<String> {
    let root = ctx.real_root();
    let real = |path: &String| {
        if path.starts_with('~') {
            return ctx.files.real(path);
        }
        let asked = resolve(&root, path);
        let real = ctx.files.real(&asked);
        keep(asked, &real);
        real
    };
    paths.iter().map(real).collect()
}

pub fn place(asked: &str) -> Option<String> {
    held().get(asked).cloned()
}

#[cfg(test)]
mod tests;
