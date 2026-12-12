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
mod tests {
    use super::keep;

    #[test]
    fn a_kept_output_is_a_new_file_holding_the_whole_text() {
        let first = keep("one\ntwo\n").unwrap();
        let second = keep("three\n").unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "one\ntwo\n");
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "three\n");
        std::fs::remove_file(first).unwrap();
        std::fs::remove_file(second).unwrap();
    }
}
