use super::*;

#[test]
fn yaml_and_properties_flatten_to_dotted_keys() {
    let mut found = Properties::new();
    read(
        "src/main/resources/application.yml",
        "app:\n  topics:\n    orders: order-created # the main one\n    refunds: \"refunds\"\n  name: billing\nlist:\n  - a\n",
        &mut found,
    );
    read(
        "application-dev.properties",
        "# x\napp.queue=payments\napp.topics.orders=ignored\n",
        &mut found,
    );
    assert_eq!(
        found.get("app.topics.orders").map(String::as_str),
        Some("order-created")
    );
    assert_eq!(
        found.get("app.topics.refunds").map(String::as_str),
        Some("refunds")
    );
    assert_eq!(found.get("app.name").map(String::as_str), Some("billing"));
    assert_eq!(found.get("app.queue").map(String::as_str), Some("payments"));
}

#[test]
fn a_placeholder_takes_its_value_or_its_default() {
    let mut found = Properties::new();
    found.insert("app.topic".into(), "order-created".into());
    assert_eq!(
        resolve("${app.topic}", &found),
        Some("order-created".into())
    );
    assert_eq!(
        resolve("${app.missing:fallback}", &found),
        Some("fallback".into())
    );
    assert_eq!(resolve("${app.missing}", &found), None);
    assert_eq!(resolve("plain", &found), None);
    assert!(settings_file("src/main/resources/application-prod.yaml"));
    assert!(!settings_file("src/app.yml"));
}
