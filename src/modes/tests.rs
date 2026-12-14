use super::all;

#[test]
fn modes_come_in_cycling_order_with_unique_names() {
    let names: Vec<&str> = all().iter().map(|mode| mode.name()).collect();
    assert_eq!(names, vec!["default", "accept_edits", "plan", "bypass"]);
}

#[test]
fn every_mode_but_the_default_names_itself_in_the_footer() {
    let empty: Vec<bool> = all().iter().map(|mode| mode.footer().is_empty()).collect();
    assert_eq!(empty, vec![true, false, false, false]);
}

#[test]
fn a_mode_is_found_by_its_name_and_an_unknown_one_lists_them_all() {
    assert_eq!(super::named("plan"), Ok(2));
    let wrong = super::named("careless").unwrap_err();
    assert!(
        wrong.contains("default, accept_edits, plan, bypass"),
        "{wrong}"
    );
}
