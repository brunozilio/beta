use super::{CHANNEL, Nothing};
use json::Value;
use sdk::ports::{Browser, Files, Vault};

#[test]
fn every_lent_port_refuses_and_says_where_to_do_it() {
    let refused = Some(CHANNEL.to_string());
    assert_eq!(Vault::get(&Nothing, "key").err(), refused);
    assert_eq!(
        Vault::put(&Nothing, "key", Some(&Value::Null)).err(),
        refused
    );
    assert_eq!(Files::read(&Nothing, "/a").err(), refused);
    assert_eq!(Files::links(&Nothing, "/a").err(), refused);
    assert_eq!(
        Browser::open(&Nothing, "https://example.com", None).err(),
        refused
    );
}
