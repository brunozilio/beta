use super::insight_of;

#[test]
fn an_insight_needs_a_learn_line_a_known_tag_and_an_explanation() {
    let said = "learn: The proxy only covers sign-in, not the refresh.\ntag: Heads up\nexplain:\n**Refresh skips the proxy**\nThe token refresh goes straight out.";
    let found = insight_of(said).unwrap();
    assert_eq!(found.tag, "Heads up");
    assert!(found.learn.starts_with("The proxy"));
    assert!(found.explain.starts_with("**Refresh skips the proxy**"));
    assert_eq!(insight_of("learn: none"), None);
    assert_eq!(insight_of(&said.replace("Heads up", "FYI")), None);
}
