use super::{Cloud, inside, keep, kept, said};
use testkit::Shelf;

#[test]
fn a_server_is_kept_with_its_token_and_its_folders_start_at_its_own() {
    let shelf = Shelf::default();
    assert_eq!(kept(&shelf), None);
    let cloud = Cloud {
        address: "https://beta.acme.com".to_string(),
        token: "t".to_string(),
    };
    keep(&shelf, &cloud).unwrap();
    assert_eq!(kept(&shelf), Some(cloud));
    assert_eq!(inside("/home/beta", "work"), "/home/beta/work");
    assert_eq!(inside("/home/beta", "/srv/app"), "/srv/app");
    assert!(said(Some("https://a.b".to_string())).contains("https://a.b"));
}
