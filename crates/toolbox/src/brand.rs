use std::sync::OnceLock;

pub const FOLDER: &str = ".agents";

pub fn title() -> String {
    let mut letters = sys::brand::name().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

pub fn folder() -> String {
    FOLDER.to_string()
}

pub fn fill(text: &str) -> String {
    text.replace("{folder}", &folder())
        .replace("{name}", sys::brand::name())
}

pub fn filled(kept: &'static OnceLock<String>, text: &str) -> &'static str {
    kept.get_or_init(|| fill(text))
}

#[cfg(test)]
mod tests;
