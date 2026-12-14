use super::all;

#[test]
fn every_style_has_a_unique_name_a_description_and_instructions() {
    let styles = all();
    let mut names: Vec<&str> = styles.iter().map(|style| style.name()).collect();
    assert_eq!(
        names,
        vec!["concise", "proactive", "explanatory", "learning"]
    );
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), styles.len());
    assert!(styles.iter().all(|style| !style.description().is_empty()));
    assert!(styles.iter().all(|style| style.instructions().len() > 200));
}

#[test]
fn the_terse_and_autonomous_styles_remind_each_turn() {
    let reminding: Vec<&str> = all()
        .iter()
        .filter(|style| !style.reminder().is_empty())
        .map(|style| style.name())
        .collect();
    assert_eq!(reminding, vec!["concise", "proactive"]);
}

#[test]
fn a_style_is_chosen_by_its_name_and_any_other_name_is_the_default() {
    let chosen = |text: &str| super::chosen(Some(&json::Value::String(text.to_string())));
    assert_eq!(chosen("concise"), "concise");
    assert_eq!(chosen("loud"), "default");
    assert_eq!(super::chosen(None), "default");
    assert_eq!(super::checked("default"), Ok(None));
    assert!(
        super::checked("loud")
            .unwrap_err()
            .contains("default, concise")
    );
}
