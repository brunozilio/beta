use super::*;

#[test]
fn a_picked_label_gives_its_place() {
    assert_eq!(picked(&["a", "b"], Some("b")), Some(1));
    assert_eq!(picked(&["a", "b"], Some("typed")), None);
    assert_eq!(picked(&["a"], None), None);
}

#[test]
fn a_question_keeps_the_title_and_the_body() {
    let asked = question("Modelo", &["", "escolha um"], &["opus"]);
    assert_eq!(asked.text, "Modelo\nescolha um");
    assert_eq!(asked.choices.len(), 1);
}
