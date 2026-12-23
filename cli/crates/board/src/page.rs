const SCRIPT: &str = "text/javascript;charset=utf-8";
const STYLE: &str = "text/css;charset=utf-8";
const INDEX: &str = include_str!("../page/index.html");
const FONT: &str = "font/woff2";
const FIGTREE: &[u8] = include_bytes!("../page/fonts/figtree.woff2");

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
        "accounts", "app", "apps", "asking", "board", "brand", "comments", "composer", "consolepanel", "dialogs", "diffblock", "dom", "figures", "folders", "folding", "hub", "logos", "md", "menu", "models", "paths", "permissions", "pictures", "projects", "rail", "sash", "session", "settings", "side", "timeline", "tips", "cuttip", "top", "words", "cardview", "glyphs", "draft", "audit", "connect", "mcp", "cardprops", "patch", "changes", "bulk", "stages", "stepper", "squads", "users", "theme", "queue", "expand", "diffs", "address", "taskpane", "views", "review", "reviewfiles", "reviewdiff", "thread", "waiting", "marks", "inboxitem", "inbox", "avatar", "reviewmap", "reading", "reviewsteps", "stagenav", "dockroom", "reviewshots", "command", "squad", "cardglyph", "taskfill", "dock", "slots", "taskmarks", "summary", "planview", "prrows", "brief", "inboxreview", "inboxmotion", "providers", "passkeys", "picker", "modelmenu", "sheet", "idp", "scim", "auditview", "chrome", "reason", "folds", "groups", "starts", "tasklist", "reviewstep", "nextstep", "taskhead", "taskmenu", "stays", "exits", "stopping", "inboxvisit", "edits", "pinned", "trust", "rules", "opinion", "planedit", "home", "homeview", "profile", "pulse", "setkit", "settingspages", "accountrun", "accountrows", "accountview", "auditchart", "auditlist", "auditquery", "auditacts", "lastmodels", "askmodel", "makers", "spending", "spendingquery", "spendingview", "spendingchart", "spendingparts", "modelgrid", "receipt", "explored", "filed", "memory", "verbs", "aside", "people", "invite", "planparts", "planbar", "plandoc", "follow", "live", "taskmodels", "stagemodels", "modes", "taskprogress", "permitted", "kept", "pressing", "background", "ansi", "apart", "apartview", "chips", "terminal", "stream", "answering", "agentstore", "agentitems", "agentview", "pulls", "pullblock", "mergeway", "stay", "typing", "lanes", "server", "usage", "updating", "version", "preview", "driver", "made", "paper", "mp4", "filming", "pieces", "reel", "viewer", "piece", "saving", "lightbox", "findings", "findingacts", "drawing", "rights", "failing", "failacts", "investigating",
    ]
}

fn sheet(path: &str) -> Option<&'static str> {
    served![path; ".css";
        "styles", "shell", "board", "inbox", "timeline", "task", "changes", "composer", "review", "findings", "projects", "settings", "users", "taskpane", "taskdata", "idp", "audit", "spending", "trust", "apart", "piece", "drawing", "phone",
    ]
}

pub fn page(path: &str) -> (&'static str, &'static [u8]) {
    if path == "/fonts/figtree.woff2" {
        return (FONT, FIGTREE);
    }
    if let Some(text) = sheet(path) {
        return (STYLE, text.as_bytes());
    }
    match script(path) {
        Some(text) => (SCRIPT, text.as_bytes()),
        None => ("text/html;charset=utf-8", INDEX.as_bytes()),
    }
}

#[cfg(test)]
mod tests;
