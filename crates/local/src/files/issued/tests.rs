use super::*;

#[test]
fn only_a_whole_path_handed_out_as_real_counts_as_judged() {
    issue(Path::new("/issued-tests/judged/a.txt"));
    issue(Path::new("/issued-tests/judged/a.txt"));
    issue(Path::new("issued-tests/relative.txt"));
    assert!(issued(Path::new("/issued-tests/judged/a.txt")));
    assert!(!issued(Path::new("/issued-tests/judged/b.txt")));
    assert!(!issued(Path::new("issued-tests/relative.txt")));
}
