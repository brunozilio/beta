use super::{Link, scoped};

#[test]
fn a_link_is_read_back_as_it_was_written_and_an_unknown_scope_is_left_out() {
    let link = Link {
        id: "l1".to_string(),
        client: "https://a.test/c.json".to_string(),
        name: "Claude".to_string(),
        scopes: scoped("work everything see"),
        squad: Some("s1".to_string()),
        renews: true,
    };
    assert_eq!(link.scopes, ["see", "work"]);
    assert_eq!(Link::read(&link.value()), Some(link));
}
