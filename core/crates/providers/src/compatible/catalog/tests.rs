use super::page;

#[test]
fn chat_models_are_listed_with_their_window_and_the_others_are_left_out() {
    let listed = json::parse(
        r#"{"data":[
                {"id":"gpt-5.5"},
                {"id":"qwen/qwen-3-coder","context_length":262144},
                {"id":"text-embedding-3-large"},
                {"id":"whisper-1"},
                {"id":" "}
            ]}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let models = page(&listed).unwrap_or_else(|e| panic!("{e}")).models;
    let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
    assert_eq!(ids, ["compatible:gpt-5.5", "compatible:qwen/qwen-3-coder"]);
    assert_eq!(models[0].window, None);
    assert_eq!(models[1].window, Some(262_144));
}

#[test]
fn an_answer_without_a_model_list_says_so() {
    let error = page(&json::Value::Null).err().unwrap_or_default();
    assert!(error.contains("`data`"), "{error}");
}
