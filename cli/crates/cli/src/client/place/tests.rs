use super::Place;
use remote::Far;
use std::path::Path;

#[test]
fn only_a_far_place_draws_ahead_and_each_says_how_to_come_back() {
    let name = sys::brand::name();
    let here = Place::Here(Path::new("/h"));
    assert!(here.echo().is_none());
    assert_eq!(here.continued("s1"), format!("{name} --resume s1"));
    let there = Place::There(Far {
        home: "/h".into(),
        destination: "me@there".into(),
        identity: Some("/k".into()),
        folder: String::new(),
    });
    assert!(there.echo().is_some());
    assert_eq!(
        there.continued("s1"),
        format!("{name} connect -i /k me@there --resume s1")
    );
}
