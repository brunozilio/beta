use super::runs;

fn seen(line: &str, separators: &[char]) -> Vec<(String, bool, String)> {
    runs(line, separators)
        .into_iter()
        .map(|run| {
            (
                run.digits,
                run.grouped,
                line[run.start..run.end].to_string(),
            )
        })
        .collect()
}

#[test]
fn digits_joined_by_separators_are_one_run_with_its_literal_place() {
    assert_eq!(
        seen("card 4539 1488 0343 6467.", &[' ', '-']),
        vec![(
            "4539148803436467".to_string(),
            true,
            "4539 1488 0343 6467".to_string()
        )]
    );
    assert_eq!(
        seen("tel (11) 98765-4321", &[' ', '-', '(', ')']),
        vec![(
            "11987654321".to_string(),
            true,
            "11) 98765-4321".to_string()
        )]
    );
}

#[test]
fn digits_glued_to_letters_are_not_runs() {
    assert!(seen("v12 abc3 x4y", &[' ']).is_empty());
    assert_eq!(seen("a 12b 34", &[' ']).len(), 1);
}
