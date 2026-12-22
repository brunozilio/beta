use super::told;
use crate::testing::parsed;

fn refused(body: &str) -> bool {
    told(&parsed(body)).is_err()
}

#[test]
fn what_a_person_wrote_is_refused_when_too_long_and_never_cut() {
    let words = |count: usize| "é".repeat(count);
    assert!(!refused(&format!(r#"{{"text":"{}"}}"#, words(20_000))));
    assert!(refused(&format!(r#"{{"text":"{}"}}"#, words(20_001))));
    assert!(refused(&format!(r#"{{"feedback":"{}"}}"#, words(20_001))));
    assert!(refused(&format!(r#"{{"answers":[["{}"]]}}"#, words(4_001))));
    assert!(refused(&format!(r#"{{"answers":["{}"]}}"#, words(4_001))));
    let comment = |count: usize| format!(r#"{{"quote":"a","text":"{}"}}"#, words(count));
    assert!(!refused(&format!(r#"{{"comments":[{}]}}"#, comment(4_000))));
    assert!(refused(&format!(r#"{{"comments":[{}]}}"#, comment(4_001))));
    let many = vec![comment(1); 41].join(",");
    assert!(refused(&format!(r#"{{"comments":[{many}]}}"#)));
}
