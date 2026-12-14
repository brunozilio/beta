use super::{covers, described, host_of, shown};
use sdk::Hit;

fn hit(title: &str, url: &str) -> Hit {
    Hit {
        title: title.to_string(),
        url: url.to_string(),
        snippet: "said".to_string(),
    }
}

#[test]
fn a_domain_covers_its_subdomains_only() {
    assert_eq!(host_of("https://docs.rs:443/x?y"), "docs.rs");
    let listed = vec!["rust-lang.org".to_string()];
    assert!(covers(&listed, "doc.rust-lang.org"));
    assert!(!covers(&listed, "notrust-lang.org"));
}

#[test]
fn a_provider_without_search_tells_the_model_up_front_not_to_call_it() {
    let said = described(false);
    assert!(said.starts_with("Web search is not available"), "{said}");
    assert!(
        said.contains("do not call it") && said.contains("WebFetch"),
        "{said}"
    );
    assert!(described(true).starts_with("Search the web"));
}

#[test]
fn the_hits_are_numbered_and_kept_to_the_domains_asked() {
    let hits = vec![
        hit("Rust", "https://doc.rust-lang.org/x"),
        hit("Other", "https://ads.test"),
    ];
    let args = json::parse(r#"{"blocked_domains":["ads.test"]}"#).unwrap();
    assert_eq!(
        shown(hits.clone(), &args, "rust"),
        "1. Rust\n   https://doc.rust-lang.org/x\n   said"
    );
    let args = json::parse(r#"{"allowed_domains":["nowhere.test"]}"#).unwrap();
    assert_eq!(shown(hits, &args, "rust"), "No results for \"rust\"");
}
