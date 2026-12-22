use super::{Spaces, confluence_base};
use crate::settings::{JQL, Jira, Settings, Zephyr};
use crate::value::{list, text};
use json::Value;
use std::sync::Arc;
use testkit::ScriptedHttp;

fn jira(url: &str) -> Jira {
    Jira {
        url: url.to_string(),
        user: "me".to_string(),
        token: "t".to_string(),
        wiki: None,
        site: String::new(),
    }
}

#[test]
fn the_wiki_lives_beside_jira_on_the_gateway_and_on_the_site() {
    let gateway = jira("https://api.atlassian.com/ex/jira/abc");
    let base = "https://api.atlassian.com/ex/confluence/abc";
    assert_eq!(confluence_base(&gateway), base);
    assert_eq!(confluence_base(&jira("https://a.net/x")), "https://a.net");
}

#[test]
fn a_list_that_fails_is_named_and_the_others_are_kept_for_a_while() {
    let http = Arc::new(ScriptedHttp::default());
    http.says(
        200,
        r#"{"values":[{"key":"B"},{"key":"A","enabled":false},{"key":"C"},{"key":"B"}]}"#,
        &[],
    );
    let settings = Settings {
        model: String::new(),
        models: Vec::new(),
        review: String::new(),
        effort: "medium".to_string(),
        tiers: json::Value::Null,
        jira: None,
        zephyr: Some(Zephyr {
            url: "https://z.test".to_string(),
            token: "t".to_string(),
        }),
        jql: JQL.to_string(),
        sandboxed: false,
    };
    let spaces = Spaces::new(http.clone());
    let found = spaces.all(&settings, false);
    let sources = list(&found, "sources");
    let fields: Vec<&str> = sources.iter().map(|each| text(each, "field")).collect();
    assert_eq!(fields, ["jira", "confluence", "zephyr"]);
    assert_eq!(sources[0].get("connected"), Some(&Value::Bool(false)));
    assert_eq!(sources[0].get("spaces"), Some(&Value::Null));
    assert_eq!(
        sources[2].get("spaces").map(Value::to_json).unwrap(),
        r#"[{"key":"B","name":"B"},{"key":"C","name":"C"}]"#
    );
    assert_eq!(spaces.all(&settings, false), found);
    http.says(500, "", &[]);
    let again = spaces.all(&settings, true);
    let tests = &list(&again, "sources")[2];
    assert_eq!(tests.get("connected"), Some(&Value::Bool(true)));
    assert_eq!(tests.get("spaces"), Some(&Value::Null));
    assert_eq!(text(tests, "problem"), "z.test answered 500");
}
