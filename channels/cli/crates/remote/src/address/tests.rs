use super::*;

#[test]
fn the_pairing_link_is_short_enough_for_a_small_code() {
    let key = "0123456789abcdef0123456789abcdef";
    let link = pairing("192.168.100.200", 47476, key);
    assert_eq!(
        link,
        format!(
            "{}://r?h=192.168.100.200&p=47476&k={key}",
            sys::brand::name()
        )
    );
    assert!(link.len() <= 78);
}

#[test]
fn a_query_value_is_found_by_its_name() {
    assert_eq!(query("a=1&key=xyz", "key"), Some("xyz"));
    assert_eq!(query("a=1", "key"), None);
}
