use super::*;
use crate::theme::Level;

fn plain() -> Theme {
    Theme::new(Level::Plain)
}

fn gauge<'a>(slices: &'a [Slice<'a>], buffer: u64) -> Gauge<'a> {
    Gauge {
        model: "mock:demo",
        slices,
        buffer,
        window: 1_000,
    }
}

fn slice(label: &str, tokens: u64) -> Slice<'_> {
    Slice {
        label,
        tokens,
        paint: Theme::dim,
    }
}

#[test]
fn the_grid_has_one_cell_per_hundredth_with_the_buffer_last() {
    let slices = [slice("System prompt", 100), slice("Messages", 1)];
    let lines = render(&plain(), &gauge(&slices, 30));
    let grid: String = lines[1..=10]
        .iter()
        .map(|line| line.chars().take(19).collect::<String>())
        .collect();
    assert_eq!(grid.matches(USED).count(), 11);
    assert_eq!(grid.matches(BUFFER).count(), 3);
    assert_eq!(grid.matches(FREE).count(), 86);
    assert!(lines[10].ends_with(&format!("{BUFFER} {BUFFER} {BUFFER}")));
}

#[test]
fn the_legend_names_each_category_with_tokens_and_share() {
    let slices = [slice("System prompt", 100), slice("Skills", 0)];
    let text = render(&plain(), &gauge(&slices, 30)).join("\n");
    assert!(text.contains("Context usage"));
    assert!(text.contains("mock:demo"));
    assert!(text.contains("100/1.0k tokens (10%)"));
    assert!(text.contains("System prompt: 100 (10%)"));
    assert!(text.contains("Free space: 870 (87%)"));
    assert!(text.contains("Autocompact buffer: 30 (3%)"));
    assert!(!text.contains("Skills"));
}

#[test]
fn a_full_window_never_overflows_the_grid() {
    let slices = [slice("Messages", 5_000)];
    let lines = render(&plain(), &gauge(&slices, 30));
    let grid: String = lines[1..=10]
        .iter()
        .map(|line| line.chars().take(19).collect::<String>())
        .collect();
    assert_eq!(grid.matches(USED).count(), 97);
    assert_eq!(grid.matches(BUFFER).count(), 3);
}
