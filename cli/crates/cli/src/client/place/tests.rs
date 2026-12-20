use super::super::cloud::Cloud;
use super::Place;
use std::path::Path;
use std::time::Duration;

#[test]
fn only_a_server_draws_ahead_and_each_place_says_how_to_come_back() {
    let name = sys::brand::name();
    let here = Place::Here(Path::new("/h"));
    assert!(here.echo().is_none());
    assert_eq!(here.continued("s1"), format!("{name} --resume s1"));
    let cloud = Cloud {
        address: "https://beta.acme.com".into(),
        token: "t".into(),
    };
    let there = Place::Cloud(cloud, String::new());
    assert!(there.echo().is_some());
    assert_eq!(
        there.continued("s1"),
        format!("{name} connect https://beta.acme.com --resume s1")
    );
}

#[test]
fn a_session_a_server_no_longer_has_is_given_up_only_after_a_while() {
    let here = Place::Here(Path::new("/h"));
    assert!(!here.gone(Duration::from_secs(60)));
    let cloud = Cloud {
        address: "https://beta.acme.com".into(),
        token: "t".into(),
    };
    let there = Place::Cloud(cloud, String::new());
    assert!(!there.gone(Duration::from_secs(5)));
    assert!(there.gone(Duration::from_secs(8)));
    assert!(there.pause() > here.pause());
}
