pub struct Page {
    pub kind: &'static str,
    pub text: &'static str,
}

const SCRIPT: &str = "text/javascript; charset=utf-8";

pub fn page(path: &str) -> Option<Page> {
    let (kind, text) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_str!("../page/index.html"),
        ),
        "/style.css" => ("text/css; charset=utf-8", include_str!("../page/style.css")),
        "/app.js" => (SCRIPT, include_str!("../page/app.js")),
        "/talk.js" => (SCRIPT, include_str!("../page/talk.js")),
        "/timeline.js" => (SCRIPT, include_str!("../page/timeline.js")),
        "/asks.js" => (SCRIPT, include_str!("../page/asks.js")),
        "/dom.js" => (SCRIPT, include_str!("../page/dom.js")),
        _ => return None,
    };
    Some(Page { kind, text })
}
