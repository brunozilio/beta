const SCRIPT: &str = "text/javascript;charset=utf-8";
const STYLE: &str = "text/css;charset=utf-8";
const INDEX: &str = include_str!("../page/index.html");

macro_rules! served {
    ($path:expr; $extension:literal; $($name:literal),* $(,)?) => {
        match $path {
            $(concat!("/", $name, $extension) => Some(include_str!(concat!("../page/", $name, $extension))),)*
            _ => None,
        }
    };
}

fn script(path: &str) -> Option<&'static str> {
    served![path; ".js";
        "accounts", "app", "asking", "board", "brand", "comments", "composer", "consolepanel", "dialogs", "diffblock", "dom", "editor", "figures", "folders", "folding", "hub", "logos", "md", "menu", "models", "paths", "permissions", "pictures", "projects", "rail", "sash", "session", "settings", "side", "timeline", "tips", "top", "words", "cardview", "glyphs", "draft", "audit", "connect", "mcp", "cardprops", "patch", "changes", "stages", "stepper", "verdict", "squads", "users", "myaccount", "theme", "queue", "expand", "diffs", "layout", "panes", "views", "review", "reviewfiles", "reviewdiff", "thread", "waiting", "marks", "inboxitem", "inbox",
    ]
}

fn sheet(path: &str) -> Option<&'static str> {
    served![path; ".css";
        "styles", "shell", "board", "inbox", "timeline", "task", "changes", "composer", "review", "projects", "settings", "users", "panes",
    ]
}

pub fn page(path: &str) -> (&'static str, &'static str) {
    if let Some(text) = sheet(path) {
        return (STYLE, text);
    }
    match script(path) {
        Some(text) => (SCRIPT, text),
        None => ("text/html;charset=utf-8", INDEX),
    }
}

#[cfg(test)]
mod tests;
