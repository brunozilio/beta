use super::{folder, who};
use crate::machine::Programs;
use crate::owners::Owner;
use crate::value::{said, text};
use json::Value;
use std::path::Path;

const COUNT: &str = "GIT_CONFIG_COUNT";
const HELPER: &str = "credential.https://github.com.helper";
const SIGNED: &str = "!gh auth git-credential";
const INSTEAD: &str = "url.https://github.com/.insteadOf";

type Variables = Vec<(String, String)>;

pub fn signing(at: &Path) -> Variables {
    let variable = |name: &str, value: &str| (name.to_string(), value.to_string());
    vec![
        variable("GH_CONFIG_DIR", &at.to_string_lossy()),
        variable("GH_TOKEN", ""),
        variable("GITHUB_TOKEN", ""),
        variable("GH_PROMPT_DISABLED", "1"),
        variable("BROWSER", "true"),
    ]
}

pub fn author(who: &Value) -> (String, String) {
    let (login, id) = (text(who, "login"), said(who.get("id")));
    let email = format!("{id}+{login}@users.noreply.github.com");
    (text(who, "name").to_string(), email)
}

pub fn server(programs: &Programs) -> Programs {
    programs.configured(&[(HELPER.to_string(), SIGNED.to_string())])
}

pub fn environment(programs: &Programs, whose: Option<(&Path, &Owner)>) -> Variables {
    let mut pairs = vec![
        (HELPER, String::new()),
        (HELPER, SIGNED.to_string()),
        (INSTEAD, "git@github.com:".to_string()),
        (INSTEAD, "ssh://git@github.com/".to_string()),
    ];
    if let Some(who) = whose.and_then(|(home, owner)| who(home, owner)) {
        let (name, email) = author(&who);
        pairs.extend([("user.name", name), ("user.email", email)]);
    }
    let before = programs
        .variable(COUNT)
        .and_then(|count| count.parse::<usize>().ok());
    let before = before.unwrap_or(0);
    let mut all = whose.map_or_else(Vec::new, |(home, owner)| signing(&folder(home, owner)));
    all.push((COUNT.to_string(), (before + pairs.len()).to_string()));
    for (at, (key, value)) in pairs.into_iter().enumerate() {
        let at = before + at;
        all.push((format!("GIT_CONFIG_KEY_{at}"), key.to_string()));
        all.push((format!("GIT_CONFIG_VALUE_{at}"), value));
    }
    all
}
