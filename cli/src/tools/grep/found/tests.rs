use super::*;

#[test]
fn a_type_names_the_endings_it_covers() {
    assert_eq!(of_type("ts", "web/a.tsx"), Ok(true));
    assert_eq!(of_type("rust", "a.ts"), Ok(false));
    assert!(
        of_type("cobol", "a.cbl")
            .unwrap_err()
            .contains("pass glob instead")
    );
}

#[test]
fn context_lines_go_around_each_match_with_a_separator_between_groups() {
    let text = "a\nhit\nb\nc\nd\ne\nhit\nf\n";
    let context = Context {
        before: 1,
        after: 1,
        numbered: true,
    };
    let shown = content("x", text, &[1, 6], &context);
    assert_eq!(
        shown,
        [
            "x-1-a", "x:2:hit", "x-3-b", "--", "x-6-e", "x:7:hit", "x-8-f"
        ]
    );
}

#[test]
fn a_multiline_pattern_is_found_at_the_line_it_starts() {
    let regex = Regex::new("open\\s+close", false).unwrap();
    let text = "x\nopen\nclose\ny\n";
    assert_eq!(
        lines_matching(text, &regex, true, &mut { usize::MAX }).unwrap(),
        [1]
    );
    assert!(
        lines_matching(text, &regex, false, &mut { usize::MAX })
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_context_as_large_as_a_number_can_be_shows_the_whole_file_instead_of_failing() {
    let context = Context {
        before: usize::MAX,
        after: usize::MAX,
        numbered: false,
    };
    let shown = content("x", "a\nhit\nb\n", &[1], &context);
    assert_eq!(shown, ["x-a", "x:hit", "x-b"]);
}

#[test]
fn matching_lines_stops_with_what_to_do_once_the_search_has_spent_its_fuel() {
    let regex = Regex::new("(?:[^z]x){50}q", false).unwrap();
    let text = format!("{}bq\nq\n", "ax".repeat(500));
    let mut fuel = 1_000;
    let refused = lines_matching(&text, &regex, false, &mut fuel).unwrap_err();
    assert!(refused.contains("too much work"), "{refused}");
    assert!(lines_matching(&text, &regex, true, &mut 1_000).is_err());
}
