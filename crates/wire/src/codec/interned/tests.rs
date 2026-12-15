use super::{ENTRY, Interned};

#[test]
fn a_text_declared_again_is_the_one_already_kept_and_costs_nothing_more() {
    let mut interned = Interned::new();
    let first = interned.keep("Read", 1024).unwrap();
    let held = interned.held;
    let again = interned.keep(&String::from("Read"), 1024).unwrap();
    assert!(std::ptr::eq(first, again));
    assert_eq!(interned.held, held);
    assert_eq!(interned.known.len(), 1);
}

#[test]
fn distinct_texts_past_the_limit_are_refused_while_the_kept_ones_are_still_found() {
    let limit = 4 * (ENTRY + 6);
    let mut interned = Interned::new();
    let mut kept = 0;
    let mut refused = None;
    for each in 0..1000 {
        match interned.keep(&format!("tool-{each:01}"), limit) {
            Ok(_) => kept += 1,
            Err(problem) => {
                refused = Some(problem);
                break;
            }
        }
    }
    assert_eq!(kept, 4);
    assert!(interned.held <= limit);
    let refused = refused.unwrap();
    assert!(
        refused.contains("does not fit") && refused.contains("start the program again"),
        "{refused}"
    );
    assert_eq!(interned.keep("tool-0", limit).unwrap(), "tool-0");
    assert!(interned.keep("another", limit).is_err());
}

#[test]
fn a_peer_cannot_make_the_program_keep_more_than_the_limit_with_many_small_names() {
    let limit = 1024;
    let mut interned = Interned::new();
    let kept = (0..10_000)
        .filter(|each| interned.keep(&each.to_string(), limit).is_ok())
        .count();
    assert!(kept <= limit / ENTRY, "{kept}");
}
