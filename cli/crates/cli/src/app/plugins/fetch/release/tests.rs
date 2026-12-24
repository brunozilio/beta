use super::{Release, chosen, found};
use testkit::ScriptedHttp;

const RELEASE: &str = r#"{"tag_name":"v0.2.0","assets":[
 {"name":"flow-linux-x64.tar.gz","browser_download_url":"https://github.com/o/r/releases/download/v0.2.0/flow-linux-x64.tar.gz"},
 {"name":"flow-darwin-arm64.tar.gz","browser_download_url":"https://github.com/o/r/releases/download/v0.2.0/flow-darwin-arm64.tar.gz"},
 {"name":"checksums.txt","browser_download_url":"https://github.com/o/r/releases/download/v0.2.0/checksums.txt"},
 {"name":"evil-linux-arm64.tar.gz","browser_download_url":"https://elsewhere.example/evil-linux-arm64.tar.gz"}
]}"#;

fn release(http: &ScriptedHttp, tag: Option<&str>) -> Option<Release> {
    found(http, ("o", "r"), tag).unwrap()
}

#[test]
fn the_latest_release_or_a_tag_lists_its_assets_from_the_repository_itself() {
    let http = ScriptedHttp::default();
    http.says(200, RELEASE, &[]);
    let latest = release(&http, None).unwrap();
    assert_eq!(latest.tag, "v0.2.0");
    assert_eq!(latest.assets.len(), 3);
    http.says(200, RELEASE, &[]);
    release(&http, Some("v0.2.0")).unwrap();
    let asked: Vec<String> = http
        .calls
        .lock()
        .unwrap()
        .iter()
        .map(|(url, ..)| url.clone())
        .collect();
    assert_eq!(asked[0], "https://api.github.com/repos/o/r/releases/latest");
    assert_eq!(
        asked[1],
        "https://api.github.com/repos/o/r/releases/tags/v0.2.0"
    );
}

#[test]
fn a_repository_without_releases_has_none_and_another_answer_says_to_wait() {
    let http = ScriptedHttp::default();
    http.says(404, "{}", &[]);
    assert_eq!(release(&http, None), None);
    http.says(403, "rate limited", &[]);
    let refused = found(&http, ("o", "r"), None).unwrap_err();
    assert!(refused.contains("403"), "{refused}");
}

#[test]
fn the_archive_of_this_platform_comes_with_the_checksums_or_not_at_all() {
    let http = ScriptedHttp::default();
    http.says(200, RELEASE, &[]);
    let listed = release(&http, None).unwrap();
    let (archive, sums) = chosen(&listed, None, "darwin-arm64").unwrap();
    assert_eq!(archive.name, "flow-darwin-arm64.tar.gz");
    assert_eq!(sums.name, "checksums.txt");
    assert!(chosen(&listed, None, "linux-arm64").is_none());
    let unsummed = Release {
        assets: listed
            .assets
            .iter()
            .filter(|each| each.name != "checksums.txt")
            .cloned()
            .collect(),
        ..listed.clone()
    };
    assert!(chosen(&unsummed, None, "linux-x64").is_none());
}

#[test]
fn a_release_of_several_plugins_gives_only_the_one_that_was_named() {
    let asset = |name: &str| super::Asset {
        name: name.to_string(),
        url: format!("https://github.com/o/r/releases/download/v1/{name}"),
    };
    let several = Release {
        tag: "v1".to_string(),
        notes: String::new(),
        assets: vec![
            asset("flow-linux-x64.tar.gz"),
            asset("other-flow-linux-x64.tar.gz"),
            asset("checksums.txt"),
        ],
    };
    let (archive, _) = chosen(&several, Some("flow"), "linux-x64").unwrap();
    assert_eq!(archive.name, "flow-linux-x64.tar.gz");
    assert!(chosen(&several, None, "linux-x64").is_none());
    assert!(chosen(&several, Some("absent"), "linux-x64").is_none());
}
