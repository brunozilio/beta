pub struct Page {
    pub kind: &'static str,
    pub bytes: &'static [u8],
}

const LOGO: &str = "/own/logo.png";
const FONT: &str = "/own/figtree.woff2";
const SCRIPT: &str = "text/javascript; charset=utf-8";

pub fn page(path: &str) -> Option<Page> {
    if path == LOGO {
        return Some(Page {
            kind: "image/png",
            bytes: include_bytes!("../page/logo.png"),
        });
    }
    if path == FONT {
        return Some(Page {
            kind: "font/woff2",
            bytes: include_bytes!("../page/figtree.woff2"),
        });
    }
    let (kind, text) = match path {
        "/" | "/own/authorize" => (
            "text/html; charset=utf-8",
            include_str!("../page/index.html"),
        ),
        "/own/account" => (
            "text/html; charset=utf-8",
            include_str!("../page/account.html"),
        ),
        "/own/account.js" => (SCRIPT, include_str!("../page/account.js")),
        "/own/passkey.js" => (SCRIPT, include_str!("../page/passkey.js")),
        "/own/style.css" => ("text/css; charset=utf-8", include_str!("../page/style.css")),
        "/own/app.js" => (SCRIPT, include_str!("../page/app.js")),
        "/own/focus.js" => (SCRIPT, include_str!("../page/focus.js")),
        "/own/language.js" => (SCRIPT, include_str!("../page/language.js")),
        "/own/back.js" => (SCRIPT, include_str!("../page/back.js")),
        "/own/authorize.js" => (SCRIPT, include_str!("../page/authorize.js")),
        "/own/dom.js" => (SCRIPT, include_str!("../page/dom.js")),
        "/own/kept.js" => (SCRIPT, include_str!("../page/kept.js")),
        "/own/place.js" => (SCRIPT, include_str!("../page/place.js")),
        "/own/storage.js" => (SCRIPT, include_str!("../page/storage.js")),
        "/own/theme.js" => (SCRIPT, include_str!("../page/theme.js")),
        _ => return None,
    };
    Some(Page {
        kind,
        bytes: text.as_bytes(),
    })
}
