use super::steps;

fn fills() -> Vec<(String, String)> {
    vec![(
        "Ollama".to_string(),
        "http://localhost:11434/v1".to_string(),
    )]
}

#[test]
fn only_what_is_missing_is_asked_and_the_address_offers_its_suggestions() {
    let both = steps("", "", &fills());
    let headers: Vec<&str> = both.iter().map(|step| step.header.as_str()).collect();
    assert_eq!(headers, ["Address", "Key"]);
    assert_eq!(both[0].fills, fills());
    assert!(both[1].secret && !both[0].secret);
    assert!(both[1].optional && !both[0].optional);
    assert_eq!(steps("https://a.test", "", &fills())[0].header, "Key");
    assert_eq!(steps("", "sk-1", &fills())[0].header, "Address");
}
