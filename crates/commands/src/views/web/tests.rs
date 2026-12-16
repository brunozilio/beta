use super::chosen;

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
