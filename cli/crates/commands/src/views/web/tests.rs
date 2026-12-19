use super::{chosen, port, shown};

fn pages(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn the_only_plugin_with_a_page_is_chosen_without_a_name() {
    assert_eq!(chosen(&pages(&["flow"]), ""), Ok("flow".to_string()));
}

#[test]
fn a_named_plugin_must_serve_a_page() {
    assert_eq!(
        chosen(&pages(&["flow", "other"]), "other"),
        Ok("other".to_string())
    );
    assert!(chosen(&pages(&["flow"]), "missing").is_err());
}

#[test]
fn no_page_or_several_without_a_name_are_refused() {
    assert!(chosen(&[], "").is_err());
    let several = chosen(&pages(&["flow", "other"]), "").unwrap_err();
    assert!(several.contains("flow, other"), "{several}");
}

#[test]
fn the_port_to_forward_is_read_from_the_address() {
    assert_eq!(port("http://127.0.0.1:4747/"), Some(4747));
    assert_eq!(port("http://localhost:80"), Some(80));
    assert_eq!(port("http://localhost/"), None);
}

#[test]
fn the_address_is_told_without_the_code_that_enters_once() {
    let address = shown("http://127.0.0.1:4749/#code=abc");
    assert_eq!(address, "http://127.0.0.1:4749");
    assert_eq!(
        shown("http://127.0.0.1:80/flow"),
        "http://127.0.0.1:80/flow"
    );
}
