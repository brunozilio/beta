use encoding::sha256::sha256_hex;
use std::sync::LazyLock;

const SCRIPT: &str = "text/javascript;charset=utf-8";
const STYLE: &str = "text/css;charset=utf-8";
const HTML: &str = "text/html;charset=utf-8";
const INDEX: &str = include_str!("../page/index.html");
const FONT: &str = "font/woff2";
const FIGTREE: &[u8] = include_bytes!("../page/fonts/figtree.woff2");
const VERSIONED: &str = "/v/";
const SHEET: &str = "/page.css";
const DIGITS: usize = 16;

type Named = (&'static str, &'static str);

macro_rules! named {
    ($extension:literal; $($name:literal),* $(,)?) => {
        &[$((concat!("/", $name, $extension), include_str!(concat!("../page/", $name, $extension))),)*]
    };
}

const SCRIPTS: &[Named] = named![".js";
    "accounts", "app", "apps", "asking", "author", "board", "brand", "comments", "composer", "consolepanel", "dialogs", "diffblock", "dom", "figures", "folders", "folding", "hub", "logos", "md", "menu", "models", "paths", "permissions", "pictures", "projects", "rail", "sash", "session", "settings", "side", "timeline", "tips", "cuttip", "top", "words", "cardview", "glyphs", "draft", "audit", "connect", "mcp", "cardprops", "patch", "changes", "bulk", "stages", "stepper", "squads", "users", "theme", "queue", "expand", "diffs", "address", "taskpane", "views", "review", "reviewfiles", "reviewdiff", "thread", "waiting", "marks", "inboxitem", "inbox", "avatar", "reviewmap", "reading", "reviewsteps", "stagenav", "dockroom", "reviewshots", "command", "squad", "cardglyph", "taskfill", "dock", "slots", "taskmarks", "summary", "planview", "prrows", "brief", "inboxreview", "inboxmotion", "providers", "passkeys", "picker", "modelmenu", "sheet", "idp", "scim", "auditview", "chrome", "reason", "folds", "groups", "starts", "tasklist", "reviewstep", "nextstep", "taskhead", "taskmenu", "stays", "exits", "stopping", "inboxvisit", "edits", "pinned", "trust", "rules", "opinion", "planedit", "home", "homeview", "profile", "pulse", "setkit", "settingspages", "accountrun", "accountrows", "accountview", "auditchart", "auditlist", "auditquery", "auditacts", "lastmodels", "askmodel", "makers", "spending", "spendingquery", "spendingview", "spendingchart", "spendingparts", "filterchips", "dashboard", "dashparts", "dashview", "dashquery", "modelgrid", "receipt", "explored", "filed", "memory", "verbs", "aside", "people", "invite", "planparts", "planbar", "plandoc", "follow", "tasksync", "rights", "failing", "failacts", "investigating", "search", "live", "taskmodels", "stagemodels", "modes", "permitted", "kept", "pressing", "background", "ansi", "apart", "apartview", "chips", "terminal", "stream", "answering", "agentstore", "agentitems", "agentview", "pulls", "pullblock", "mergeway", "stay", "typing", "lanes", "pressed", "alerts", "alertnews", "alertspage", "halting", "network", "waitline", "queuepage", "server", "usage", "updating", "version", "preview", "driver", "made", "paper", "mp4", "filming", "pieces", "reel", "viewer", "piece", "saving", "lightbox", "findings", "findingacts", "limits", "drawing", "workers", "crew", "keys", "settingsfind", "shortcuts", "modkey", "devices",
];

const SHEETS: &[Named] = named![".css";
    "styles", "shell", "board", "inbox", "timeline", "task", "changes", "composer", "review", "findings", "projects", "settings", "users", "taskpane", "taskdata", "idp", "audit", "spending", "dashboard", "trust", "apart", "piece", "drawing", "phone",
];

static BUILT: LazyLock<Built> = LazyLock::new(built);

struct Built {
    root: String,
    sheet: String,
    index: String,
}

fn of(files: &[Named], path: &str) -> Option<&'static str> {
    let found = files.iter().find(|(name, _)| *name == path);
    found.map(|(_, text)| *text)
}

fn linked(line: &str) -> Option<&'static str> {
    let path = line.strip_prefix("<link rel=\"stylesheet\" href=\"")?;
    of(SHEETS, path.strip_suffix("\">")?)
}

fn built() -> Built {
    let sheet: String = INDEX.lines().filter_map(linked).collect();
    let scripts = SCRIPTS.iter().flat_map(|(name, text)| [*name, *text]);
    let whole: String = [INDEX, &sheet].into_iter().chain(scripts).collect();
    let mut root = format!("{VERSIONED}{}", sha256_hex(whole.as_bytes()));
    root.truncate(VERSIONED.len() + DIGITS);
    let ahead = SCRIPTS
        .iter()
        .map(|(name, _)| format!("<link rel=\"modulepreload\" href=\"{root}{name}\">\n"));
    let ahead: String = ahead.collect();
    let links = format!("<link rel=\"stylesheet\" href=\"{root}{SHEET}\">\n{ahead}</head>");
    let lines = INDEX.lines().filter(|line| linked(line).is_none());
    let index = lines.collect::<Vec<_>>().join("\n");
    let index = index
        .replacen("</head>", &links, 1)
        .replace("src=\"/theme.js\"", &format!("src=\"{root}/theme.js\""))
        .replace("src=\"/app.js\"", &format!("src=\"{root}/app.js\""));
    Built { root, sheet, index }
}

pub struct Page {
    pub kind: &'static str,
    pub body: &'static [u8],
    pub lasting: bool,
}

fn unversioned(path: &str) -> Option<(&str, bool)> {
    let rest = path.strip_prefix(VERSIONED)?;
    let at = rest.find('/')?;
    let own = path.strip_prefix(BUILT.root.as_str());
    Some((&rest[at..], own.is_some_and(|rest| rest.starts_with('/'))))
}

pub fn page(path: &str) -> Page {
    let (path, lasting) = unversioned(path).unwrap_or((path, false));
    let shown = |kind, body: &'static str| Page {
        kind,
        body: body.as_bytes(),
        lasting,
    };
    if path == "/fonts/figtree.woff2" {
        return Page {
            kind: FONT,
            body: FIGTREE,
            lasting: true,
        };
    }
    if path == SHEET {
        return shown(STYLE, &BUILT.sheet);
    }
    if let Some(text) = of(SHEETS, path) {
        return shown(STYLE, text);
    }
    if let Some(text) = of(SCRIPTS, path) {
        return shown(SCRIPT, text);
    }
    Page {
        kind: HTML,
        body: BUILT.index.as_bytes(),
        lasting: false,
    }
}

#[cfg(test)]
mod tests;
