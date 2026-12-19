pub struct Page {
    pub kind: &'static str,
    pub text: &'static str,
}

const SCRIPT: &str = "text/javascript; charset=utf-8";

pub fn page(path: &str) -> Option<Page> {
    let (kind, text) = match path {
        "/" | "/sessions" => (
            "text/html; charset=utf-8",
            include_str!("../page/index.html"),
        ),
        "/own/style.css" => ("text/css; charset=utf-8", include_str!("../page/style.css")),
        "/own/app.js" => (SCRIPT, include_str!("../page/app.js")),
        "/own/talk.js" => (SCRIPT, include_str!("../page/talk.js")),
        "/own/timeline.js" => (SCRIPT, include_str!("../page/timeline.js")),
        "/own/asks.js" => (SCRIPT, include_str!("../page/asks.js")),
        "/own/dom.js" => (SCRIPT, include_str!("../page/dom.js")),
        _ => return None,
    };
    Some(Page { kind, text })
}
