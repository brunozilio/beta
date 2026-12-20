const SCRIPT: &str = "text/javascript;charset=utf-8";
const INDEX: &str = include_str!("../page/index.html");

macro_rules! scripts {
    ($path:expr; $($name:literal),* $(,)?) => {
        match $path {
            $(concat!("/", $name, ".js") => Some(include_str!(concat!("../page/", $name, ".js"))),)*
            _ => None,
        }
    };
}

fn script(path: &str) -> Option<&'static str> {
    scripts![path;
        "accounts", "app", "asking", "board", "brand", "comments", "composer", "consolepanel", "dialogs",
        "diff", "diffblock", "dom", "editor", "figures", "folders", "folding", "foot", "hub", "logos", "md", "models", "paths", "permissions", "pictures", "projects", "sash", "session", "settings", "timeline", "words",
    ]
}

pub fn page(path: &str) -> (&'static str, &'static str) {
    if path == "/styles.css" {
        return ("text/css;charset=utf-8", include_str!("../page/styles.css"));
    }
    match script(path) {
        Some(text) => (SCRIPT, text),
        None => ("text/html;charset=utf-8", INDEX),
    }
}

#[cfg(test)]
mod tests;
