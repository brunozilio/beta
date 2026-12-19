use super::{Place, place_of};

fn place(start: usize, before: &[&str], after: &[&str]) -> Option<Place> {
    let owned = |lines: &[&str]| lines.iter().map(|line| line.to_string()).collect();
    Some(Place {
        start,
        before: owned(before),
        after: owned(after),
    })
}

#[test]
fn an_edit_is_placed_at_the_line_its_new_text_starts_on_with_the_lines_around_it() {
    let content = "a\nb\nc\nnew one\nnew two\nd\ne\nf\ng";
    assert_eq!(
        place_of(content, "new one\nnew two"),
        place(4, &["b", "c"], &["d", "e", "f"])
    );
    assert_eq!(
        place_of("first\nsecond", "first"),
        place(1, &[], &["second"])
    );
    assert_eq!(place_of("a\nb", "zzz"), None);
    assert_eq!(place_of("a\nb", ""), None);
}
