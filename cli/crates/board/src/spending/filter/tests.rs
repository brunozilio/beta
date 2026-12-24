use super::Filter;

#[test]
fn a_filter_that_makes_no_sense_is_refused_in_words() {
    for (query, wanted) in [
        ("since=soon", "`since`"),
        ("edges=3,1", "`edges`"),
        ("who=a%0Ab", "`who`"),
    ] {
        let refused = Filter::asked(query).unwrap_err();
        assert!(refused.contains(wanted), "{refused}");
    }
    let long = format!("model={}", "m".repeat(257));
    assert!(Filter::asked(&long).unwrap_err().contains("too long"));
}

#[test]
fn a_part_not_chosen_holds_for_everything() {
    let filter = Filter::asked("squad=pay&since=5&until=9").unwrap();
    let given = |squad: &str| ["ana", squad, "server:a", "m"].map(str::to_string);
    assert_eq!(filter.missed(&given("pay")), [false; 4]);
    assert_eq!(filter.missed(&given("web")), [false, true, false, false]);
    assert!(filter.dated(5) && !filter.dated(9) && !filter.dated(4));
}

#[test]
fn only_a_plain_yes_asks_for_tasks_only() {
    assert!(Filter::asked("squad=pay&tasks=1").unwrap().tasks);
    for query in ["", "tasks=", "tasks=0"] {
        assert!(!Filter::asked(query).unwrap().tasks, "{query}");
    }
}
