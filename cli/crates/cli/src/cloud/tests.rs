use super::{VERBS, asked};
use crate::installer::script;

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn cloud_takes_only_the_verbs_it_knows() {
    for verb in VERBS {
        let asked = asked(&words(&format!("cloud {verb}")));
        assert_eq!(asked, Ok(Some(vec![verb.to_string()])));
    }
    let now = asked(&words("cloud update --now"));
    assert_eq!(now, Ok(Some(words("update --now"))));
    assert!(asked(&words("cloud stop --now")).is_err());
    assert!(asked(&words("cloud")).is_err());
    assert!(asked(&words("cloud destroy")).is_err());
    assert_eq!(asked(&words("-p cloud")), Ok(None));
}

#[test]
fn the_installer_it_runs_is_filled_in_and_knows_every_verb() {
    let script = script();
    assert!(!script.contains("@name@") && !script.contains("@repository@"));
    for verb in VERBS {
        let known = script.lines().any(|line| {
            let line = line.trim();
            line.starts_with(&format!("{verb})")) || line.starts_with(&format!("server | {verb})"))
        });
        assert!(known, "{verb}");
    }
}
