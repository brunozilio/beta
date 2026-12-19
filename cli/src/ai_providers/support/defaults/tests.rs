use super::{all, among, read};

#[test]
fn every_table_is_read_with_its_values_as_written_and_an_unknown_provider_has_none() {
    let tables = all(&["[one]\napi = \"https://one.test/v1\"\n", "[two]\n"]).unwrap();
    let named: Vec<&str> = tables.iter().map(|table| table.provider.as_str()).collect();
    assert_eq!(named, ["one", "two"]);
    let api = among(&tables, "one").iter().find(|each| each.key == "api");
    assert_eq!(api.map(|each| each.default), Some("https://one.test/v1"));
    assert!(among(&tables, "two").is_empty());
    assert!(among(&tables, "nobody").is_empty());
}

#[test]
fn a_value_that_is_not_text_is_refused_with_the_table_name() {
    let error = read("[lines]\nport = 8080\n").err().unwrap();
    assert!(
        error.contains("[lines]") && error.contains("quotes"),
        "{error}"
    );
}
