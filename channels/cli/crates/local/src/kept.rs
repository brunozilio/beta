use std::sync::atomic::{AtomicUsize, Ordering};

static KEPT: AtomicUsize = AtomicUsize::new(0);

pub fn keep(text: &str) -> Option<String> {
    let number = KEPT.fetch_add(1, Ordering::Relaxed);
    let name = format!(
        "{}-output-{}-{number}.log",
        sys::brand::name(),
        std::process::id()
    );
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, text).ok()?;
    Some(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
