use super::client;
use crate::Telemetry;

fn plain(attributes: Vec<(String, String)>) -> Telemetry {
    Telemetry {
        endpoint: "http://localhost:4318".to_string(),
        headers: Vec::new(),
        attributes,
    }
}

#[test]
fn the_client_becomes_branded_resource_attributes() {
    let named = client(plain(Vec::new()), Some("desk".into()), Some("2.1.0".into()));
    let key = |field: &str| format!("{}.client.{field}", sys::brand::name());
    assert_eq!(
        named.attributes,
        [
            (key("name"), "desk".to_string()),
            (key("version"), "2.1.0".to_string())
        ]
    );
}

#[test]
fn an_attribute_the_channel_set_itself_is_kept() {
    let key = format!("{}.client.name", sys::brand::name());
    let own = plain(vec![(key.clone(), "mine".to_string())]);
    let named = client(own, Some("desk".into()), None);
    assert_eq!(named.attributes, [(key, "mine".to_string())]);
}
