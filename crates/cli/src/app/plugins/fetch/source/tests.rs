use super::{Source, parse};

fn github(owner: &str, repo: &str, tag: Option<&str>) -> Source {
    Source::Github {
        owner: owner.to_string(),
        repo: repo.to_string(),
        tag: tag.map(str::to_string),
    }
}

#[test]
fn a_github_repository_is_named_by_owner_and_name_or_its_address_with_an_optional_tag() {
    let claude = github("brunozilio", "beta-provider-claude", None);
    assert_eq!(parse("brunozilio/beta-provider-claude").unwrap(), claude);
    assert_eq!(
        parse("https://github.com/brunozilio/beta-provider-claude.git").unwrap(),
        claude
    );
    assert_eq!(
        parse("https://github.com/brunozilio/beta-provider-claude/").unwrap(),
        claude
    );
    assert_eq!(
        parse("brunozilio/beta-provider-claude@v0.1.2").unwrap(),
        github("brunozilio", "beta-provider-claude", Some("v0.1.2"))
    );
    assert_eq!(
        parse("https://github.com/o/r@v1").unwrap().shown(),
        "o/r@v1"
    );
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
        "brunozilio",
        "-o/x",
        "a/b/c/d",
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
    let pinned = parse("brunozilio/beta-development-workflow@v0.2.0").unwrap();
    assert_eq!(
        pinned.untagged().shown(),
        "brunozilio/beta-development-workflow"
    );
}
