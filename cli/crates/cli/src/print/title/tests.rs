use super::asked;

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
