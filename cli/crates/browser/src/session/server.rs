use crate::relayed::Elsewhere;
use crate::value::{is_true, list, object, set, string, text, text_result, texts};
use json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

pub const ID: &str = "server";
pub const CHOOSING: [&str; 3] = [
    "list_connected_browsers",
    "select_browser",
    "switch_browser",
];
const NOW: &str = "Selected the server's own browser. Browser tools in this session now act in it, signed in to nothing, and localhost there is where your commands run; call tabs_context_mcp with createIfEmpty: true to open a tab. Call select_browser with another deviceId to go back.";
const ELSEWHERE: &str = "This localhost is the person's own computer, not where your commands run. To open what you serve, call select_browser with deviceId \"server\" and navigate there.";
const LOCAL: [&str; 4] = ["localhost", "127.0.0.1", "[::1]", "0.0.0.0"];

pub fn chosen(
    (server, far): (&AtomicBool, &dyn Elsewhere),
    name: &str,
    input: &Value,
) -> Option<Value> {
    let asked = name == "select_browser" && text(input, "deviceId").trim() == ID;
    asked.then(|| {
        server.store(true, Ordering::SeqCst);
        let now = match far.apart() {
            Some(place) => format!(
                "{NOW} This task's commands run on {place} for now, whose localhost this browser cannot reach: answer the address of the page with network_intercept, added before you navigate to it, instead of serving it."
            ),
            None => NOW.to_string(),
        };
        text_result(now, false)
    })
}

fn local(address: &str) -> bool {
    let address = address.trim();
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    LOCAL.iter().any(|host| {
        let after = rest.strip_prefix(host).map(|after| after.chars().next());
        after.is_some_and(|next| matches!(next, None | Some(':' | '/' | '?' | '#')))
    })
}

fn goes_local(name: &str, input: &Value) -> bool {
    match name {
        "navigate" => local(text(input, "url")),
        "browser_batch" => list(input, "actions").iter().any(|action| {
            let given = action.get("input").unwrap_or(&Value::Null);
            text(action, "name") == "navigate" && local(text(given, "url"))
        }),
        _ => false,
    }
}

fn listed(server: &AtomicBool, answer: &Value) -> Value {
    let used = server.load(Ordering::SeqCst);
    let found = json::parse(&texts(answer)).unwrap_or(Value::Null);
    let mut all = found.as_array().unwrap_or_default().to_vec();
    for each in all.iter_mut().filter(|_| used) {
        set(each, "inUse", Value::Bool(false));
    }
    all.push(object(vec![
        ("deviceId", string(ID)),
        ("name", string("The server's own browser")),
        ("platform", string("linux")),
        ("isLocal", Value::Bool(true)),
        ("inUse", Value::Bool(used)),
    ]));
    text_result(Value::Array(all).to_json(), false)
}

pub fn told(server: &AtomicBool, (name, input): (&str, &Value), answer: Value) -> Value {
    if name == "list_connected_browsers" {
        return listed(server, &answer);
    }
    if CHOOSING.contains(&name) && !is_true(&answer, "isError") {
        server.store(false, Ordering::SeqCst);
    }
    if !goes_local(name, input) {
        return answer;
    }
    let mut content = list(&answer, "content").to_vec();
    content.push(object(vec![
        ("type", string("text")),
        ("text", string(ELSEWHERE)),
    ]));
    let mut answer = answer;
    set(&mut answer, "content", Value::Array(content));
    answer
}

#[cfg(test)]
mod tests;
