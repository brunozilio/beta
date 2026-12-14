use super::{SOURCES, all, of, read};
use crate::ai_providers::registry::registry;

#[test]
fn every_provider_built_in_has_its_own_table_and_no_other_is_carried() {
    let tables = all(SOURCES).unwrap();
    let named: Vec<&str> = tables.iter().map(|table| table.provider.as_str()).collect();
    let providers = registry();
    let ids: Vec<&str> = providers.iter().map(|each| each.info().id).collect();
    assert_eq!(named, ids);
    for provider in &providers {
        let id = provider.info().id;
        assert!(
            !of(id).is_empty(),
            "the {id} provider has no config.toml table"
        );
        assert_eq!(provider.settings(), of(id));
    }
}

#[test]
fn a_value_is_read_as_written_and_an_unknown_provider_has_none() {
    let api = of("compatible").iter().find(|each| each.key == "api");
    assert_eq!(
        api.map(|each| each.default),
        Some("https://api.openai.com/v1")
    );
    assert!(of("nobody").is_empty());
}

#[test]
fn a_value_that_is_not_text_is_refused_with_the_table_name() {
    let error = read("[lines]\nport = 8080\n").err().unwrap();
    assert!(
        error.contains("[lines]") && error.contains("quotes"),
        "{error}"
    );
}
