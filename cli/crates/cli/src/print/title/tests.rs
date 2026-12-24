use super::{asked, classified, or_empty};
use commands::side::Classes;

fn given(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn a_title_is_asked_with_the_models_of_the_task() {
    let line = "title --model a:one --setting small_model=b:two";
    let found = asked(&given(line)).unwrap().unwrap();
    assert_eq!(found.model.as_deref(), Some("a:one"));
    assert_eq!(found.settings[0].0, "small_model");
    assert_eq!(found.prompt, "title");
    let ranks = asked(&given("priority --model a:one")).unwrap().unwrap();
    assert_eq!(ranks.prompt, "priority");
    let sorts = asked(&given("kind --model a:one")).unwrap().unwrap();
    assert_eq!(sorts.prompt, "kind");
    assert_eq!(asked(&given("access list")).unwrap(), None);
    assert!(asked(&given("title --nothing x")).is_err());
}

#[test]
fn a_priority_is_told_with_the_type_beside_it() {
    let told = classified(Classes {
        priority: "high".to_string(),
        sort: "bug".to_string(),
    });
    let wanted = [("priority", "high"), ("taskType", "bug")];
    assert_eq!(told, wanted.map(|(name, value)| (name, value.to_string())));
}

#[test]
fn a_model_that_fails_leaves_every_field_there_and_empty() {
    fn failed<T>() -> Result<T, String> {
        Err("the model is away".to_string())
    }
    let told = classified(or_empty(failed()));
    assert_eq!(
        told,
        ["priority", "taskType"].map(|name| (name, String::new()))
    );
    assert_eq!(or_empty::<String>(failed()), "");
}
