use super::level;

#[test]
fn the_effort_is_the_thinking_level_the_protocol_names() {
    let levels: Vec<&str> = ["low", "medium", "high", "xhigh", "max"]
        .into_iter()
        .map(level)
        .collect();
    assert_eq!(levels, vec!["low", "medium", "high", "high", "high"]);
}
