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
fn the_harness_is_left_only_asking_so_the_mode_hook_decides() {
    let modes = all();
    assert_eq!(modes.len(), super::JUDGES.len());
    for mode in &modes {
        let args = json::Value::Null;
        let attempt = sdk::Attempt {
            tool: "Read",
            args: &args,
            read_only: true,
            edits: false,
            paths: &[],
            root: "/work",
            files: &testkit::Memory::default(),
            skill: None,
        };
        assert_eq!(mode.decide(&attempt), sdk::Decision::Ask, "{}", mode.name());
    }
}
