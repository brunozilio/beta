use super::{Effect, Offer, all, tools};
use std::collections::HashSet;

#[test]
fn every_route_is_declared_once() {
    let routes: HashSet<&str> = all().map(|action| action.route).collect();
    assert_eq!(routes.len(), all().count());
}

#[test]
fn a_tool_has_a_name_of_its_own_and_says_what_it_does() {
    let mut names = HashSet::new();
    for (route, tool) in tools() {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte == b'_';
        assert!(
            tool.name.bytes().all(plain) && tool.name.len() <= 40,
            "{route}"
        );
        assert!(names.insert(tool.name), "{} is taken", tool.name);
        assert!(
            tool.about.ends_with('.') && tool.about.len() <= 200,
            "{route}"
        );
        assert!(
            tool.fields.iter().all(|field| !field.about.is_empty()),
            "{route}"
        );
    }
}

#[test]
fn a_route_with_an_id_takes_it_and_one_that_only_looks_changes_nothing() {
    for (route, tool) in tools() {
        let takes = tool
            .fields
            .iter()
            .any(|field| field.place == super::Place::Path);
        assert_eq!(takes, route.contains(":id"), "{route}");
        if route.starts_with("GET ") {
            assert_eq!(tool.effect, Effect::Reads, "{route}");
            let body = tool
                .fields
                .iter()
                .any(|field| field.place == super::Place::Body);
            assert!(!body, "{route} reads its fields from the query");
        }
        if route.starts_with("DELETE ") {
            assert_eq!(tool.effect, Effect::Destroys, "{route}");
        }
    }
}

#[test]
fn what_is_kept_apart_says_why() {
    for action in all() {
        if let Offer::Apart(why) = &action.offer {
            assert!(why.len() > 20, "{}", action.route);
        }
    }
}
