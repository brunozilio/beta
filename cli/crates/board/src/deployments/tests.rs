use super::*;
use crate::testing::{GH_API, Scratch, parsed, stubbed};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn target(host: &str, seen: &str) -> Value {
    parsed(&format!(
        r#"{{"host":"{host}","repo":"acme/shop","sha":"{SHA}","seen":{seen}}}"#
    ))
}

fn looked(folder: &Scratch, host: &str, seen: &str) -> Look {
    let programs = Programs::new(stubbed(folder, GH_API));
    look(&programs, &target(host, seen))
}

fn found(look: Look) -> Vec<(String, i64, &'static str, String)> {
    let Look::Found(all) = look else {
        panic!("expected deployments, got {look:?}");
    };
    all.into_iter()
        .map(|each| (each.environment, each.id, each.state, each.link))
        .collect()
}

#[test]
fn a_pull_request_address_names_its_host_and_repository() {
    assert_eq!(
        repository("https://github.com/acme/shop/pull/7"),
        Some(("github.com".to_string(), "acme/shop".to_string()))
    );
    assert_eq!(
        repository("https://Git.Acme.io/team/api.v2/pull/12").map(|found| found.0),
        Some("git.acme.io".to_string())
    );
    for refused in [
        "http://github.com/acme/shop/pull/7",
        "https://github.com/acme/shop/issues/7",
        "https://github.com/../shop/pull/7",
        "https://github.com/acme/sh op/pull/7",
        "https://github.com/acme",
    ] {
        assert_eq!(repository(refused), None, "{refused}");
    }
}

#[test]
fn only_a_plain_web_address_is_kept_as_a_link() {
    assert!(web("https://app.acme.io/"));
    assert!(web("http://localhost:3000"));
    for refused in [
        "javascript:alert(1)",
        "https://a b",
        "https://a\"onmouseover",
        "ftp://x",
    ] {
        assert!(!web(refused), "{refused}");
    }
}

#[test]
fn the_latest_deployment_of_each_environment_is_the_one_read() {
    let all = parsed(
        r#"[{"id":3,"environment":"staging"},{"id":5,"environment":"staging"},{"id":4,"environment":"production"},{"id":6,"environment":""},{"environment":"qa"}]"#,
    );
    assert_eq!(
        latest(all.as_array().unwrap()),
        vec![("staging".to_string(), 5), ("production".to_string(), 4)]
    );
}

#[test]
fn a_successful_deployment_links_where_it_was_deployed() {
    let folder = Scratch::new("deployed");
    folder.write("deployments", r#"[{"id":2,"environment":"production"}]"#);
    folder.write(
        "status-2",
        r#"[{"state":"success","environment_url":"https://app.acme.io","log_url":"https://github.com/acme/shop/actions/runs/1"}]"#,
    );
    let wanted = vec![(
        "production".to_string(),
        2,
        "deployed",
        "https://app.acme.io".to_string(),
    )];
    assert_eq!(found(looked(&folder, "github.com", "[]")), wanted);
    let log = folder.read("log");
    assert!(
        log.contains(&format!(
            "gh api repos/acme/shop/deployments?sha={SHA}&per_page=100"
        )),
        "{log}"
    );
    assert!(
        log.contains("gh api repos/acme/shop/deployments/2/statuses?per_page=1"),
        "{log}"
    );
}

#[test]
fn a_failed_deployment_links_its_log() {
    let folder = Scratch::new("failed");
    folder.write("deployments", r#"[{"id":2,"environment":"production"}]"#);
    folder.write(
        "status-2",
        r#"[{"state":"error","environment_url":"","log_url":"https://github.com/acme/shop/actions/runs/9"}]"#,
    );
    let all = found(looked(&folder, "github.com", "[]"));
    assert_eq!(all[0].2, "failed");
    assert_eq!(all[0].3, "https://github.com/acme/shop/actions/runs/9");
}

#[test]
fn several_environments_are_read_apart_and_one_without_a_status_is_pending() {
    let folder = Scratch::new("several");
    folder.write(
        "deployments",
        r#"[{"id":5,"environment":"staging"},{"id":4,"environment":"production"}]"#,
    );
    folder.write(
        "status-5",
        r#"[{"state":"success","environment_url":"javascript:alert(1)"}]"#,
    );
    folder.write("status-4", "[]");
    let all = found(looked(&folder, "github.com", "[]"));
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].2, "deployed");
    assert_eq!(all[0].3, "https://github.com/acme/shop/deployments");
    assert_eq!(all[1].2, "pending");
}

#[test]
fn a_repository_that_never_deployed_is_never_watched_again() {
    let folder = Scratch::new("never");
    folder.write("deployments", "[]");
    folder.write("any", "[]");
    assert_eq!(looked(&folder, "github.com", "[]"), Look::Never);
}

#[test]
fn a_commit_not_deployed_yet_in_a_repository_that_deploys_is_found_empty() {
    let folder = Scratch::new("notyet");
    folder.write("deployments", "[]");
    folder.write("any", r#"[{"id":1,"environment":"production"}]"#);
    assert_eq!(looked(&folder, "github.com", "[]"), Look::Found(Vec::new()));
}

#[test]
fn a_failed_read_is_tried_again_later() {
    let folder = Scratch::new("unread");
    assert_eq!(looked(&folder, "github.com", "[]"), Look::Unread);
}

#[test]
fn another_host_is_named_and_a_settled_deployment_is_not_asked_again() {
    let folder = Scratch::new("hosted");
    folder.write("deployments", r#"[{"id":2,"environment":"production"}]"#);
    let seen = r#"[{"environment":"production","deployment":2,"state":"deployed","link":"https://app.acme.io"}]"#;
    let all = found(looked(&folder, "git.acme.io", seen));
    assert_eq!(all[0].2, "deployed");
    let log = folder.read("log");
    assert!(
        log.starts_with("gh api --hostname git.acme.io repos/acme/shop/deployments?"),
        "{log}"
    );
    assert!(!log.contains("statuses"), "{log}");
}
