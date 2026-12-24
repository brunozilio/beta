use super::*;

fn meter(slices: &[(&str, u64)]) -> Meter {
    Meter {
        title: "mock:demo".to_string(),
        window: 1_000,
        buffer: 30,
        slices: slices
            .iter()
            .map(|(label, tokens)| (label.to_string(), *tokens))
            .collect(),
    }
}

fn grid(lines: &[String]) -> String {
    let rows = lines[1..=10].iter();
    rows.map(|line| line.chars().take(19).collect::<String>())
        .collect()
}

#[test]
fn the_grid_has_one_cell_per_hundredth_with_the_buffer_last() {
    let lines = drawn(&meter(&[("System prompt", 100), ("Messages", 1)]));
    let grid = grid(&lines);
    assert_eq!(grid.matches(USED).count(), 11);
    assert_eq!(grid.matches(BUFFER).count(), 3);
    assert_eq!(grid.matches(FREE).count(), 86);
    assert!(lines[10].ends_with(&format!("{BUFFER} {BUFFER} {BUFFER}")));
}

#[test]
fn the_legend_names_each_category_with_tokens_and_share() {
    let text = drawn(&meter(&[("System prompt", 100), ("Skills", 0)])).join("\n");
    for expected in [
        "Context usage",
        "mock:demo",
        "100/1.0k tokens (10%)",
        "System prompt: 100 (10%)",
        "Free space: 870 (87%)",
        "Autocompact buffer: 30 (3%)",
    ] {
        assert!(text.contains(expected), "{expected}: {text}");
    }
    assert!(!text.contains("Skills"));
}

#[test]
fn a_full_window_never_overflows_the_grid() {
    let grid = grid(&drawn(&meter(&[("Messages", 5_000)])));
    assert_eq!(grid.matches(USED).count(), 97);
    assert_eq!(grid.matches(BUFFER).count(), 3);
}
