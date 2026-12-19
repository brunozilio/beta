use super::{Source, parse};

fn github(owner: &str, repo: &str, tag: Option<&str>) -> Source {
    Source::Github {
        owner: owner.to_string(),
        repo: repo.to_string(),
        plugin: None,
        tag: tag.map(str::to_string),
    }
}

#[test]
fn a_github_repository_is_named_by_owner_and_name_or_its_address_with_an_optional_tag() {
    let claude = github("acme", "provider-claude", None);
    assert_eq!(parse("acme/provider-claude").unwrap(), claude);
    assert_eq!(
        parse("https://github.com/acme/provider-claude.git").unwrap(),
        claude
    );
    assert_eq!(
        parse("https://github.com/acme/provider-claude/").unwrap(),
        claude
    );
    assert_eq!(
        parse("acme/provider-claude@v0.1.2").unwrap(),
        github("acme", "provider-claude", Some("v0.1.2"))
    );
    assert_eq!(
        parse("https://github.com/o/r@v1").unwrap().shown(),
        "o/r@v1"
    );
}

#[test]
fn a_plugin_among_several_in_one_repository_is_named_after_it() {
    let found = parse("acme/agent/provider-claude@v1.2.0").unwrap();
    assert_eq!(found.plugin(), Some("provider-claude"));
    assert_eq!(found.url(), "https://github.com/acme/agent.git");
    assert_eq!(found.shown(), "acme/agent/provider-claude@v1.2.0");
    assert_eq!(found.untagged().shown(), "acme/agent/provider-claude");
    let addressed = parse("https://github.com/acme/agent/provider-claude@v1.2.0").unwrap();
    assert_eq!(addressed, found);
    assert!(found.offers("provider-claude").is_ok());
    assert!(found.offers("provider-grok").is_err());
}

#[test]
fn another_https_git_address_is_cloned_as_given() {
    let found = parse("https://git.example.com/team/flow.git@v2").unwrap();
    assert_eq!(found.url(), "https://git.example.com/team/flow.git");
    assert_eq!(found.tag(), Some("v2"));
}

#[test]
fn a_source_that_could_reach_elsewhere_or_run_something_is_refused() {
    for bad in [
        "",
        "acme",
        "-o/x",
        "a/b/c/d",
        "a/b/..",
        "a/b/-x",
        "a/b/c;rm",
        "../etc/passwd",
        "owner/..",
        "owner/.hidden",
        "owner/repo@",
        "owner/repo@../../x",
        "owner/repo@-x",
        "owner/repo@v1;rm",
        "owner/re po",
        "http://github.com/a/b",
        "ssh://git@github.com/a/b",
        "git@github.com:a/b.git",
        "file:///etc",
        "https://user@host.com/a/b",
        "https://host.com/a/../b",
        "https://host.com",
        "https://host.com/a b",
        "https://host.com/$(x)",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn updating_follows_the_latest_release_of_the_same_place() {
    let pinned = parse("acme/development-workflow@v0.2.0").unwrap();
    assert_eq!(pinned.untagged().shown(), "acme/development-workflow");
}
