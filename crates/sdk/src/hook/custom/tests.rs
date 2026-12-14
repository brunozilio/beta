use super::{BUILT_IN, custom};
use json::Value;

#[test]
fn a_channel_fires_an_event_of_its_own_under_its_name() {
    let input = Value::Bool(true);
    let event = custom("Deployed", &input).unwrap();
    assert_eq!(event.name(), "Deployed");
}

#[test]
fn an_event_the_core_fires_itself_or_an_empty_name_is_refused() {
    let input = Value::Null;
    for name in BUILT_IN {
        let refused = custom(name, &input).err().unwrap();
        assert!(refused.contains("the core fires itself"), "{name}");
    }
    assert!(custom(" ", &input).err().is_some());
}
