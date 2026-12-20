use super::Pending;
use std::net::{IpAddr, Ipv4Addr};

fn address(last: u8) -> Option<IpAddr> {
    Some(IpAddr::V4(Ipv4Addr::new(203, 0, 113, last)))
}

#[test]
fn a_flooding_address_replaces_only_its_own_oldest_sign_in() {
    let pending = Pending::new(100, 3);
    pending.put("theirs".into(), address(2), ("theirs", 1_000), 0);
    for each in 0..50 {
        pending.put(
            format!("flood-{each}"),
            address(1),
            ("flood", 1_000 + each),
            0,
        );
    }
    assert_eq!(pending.take("theirs", 1), Some("theirs"));
    assert_eq!(pending.take("flood-49", 1), Some("flood"));
    assert_eq!(pending.take("flood-47", 1), Some("flood"));
    assert_eq!(pending.take("flood-46", 1), None);
}

#[test]
fn without_an_address_the_oldest_of_all_goes_when_full() {
    let pending = Pending::new(2, 1);
    pending.put("first".into(), None, (1, 100), 0);
    pending.put("second".into(), None, (2, 200), 0);
    pending.put("third".into(), None, (3, 300), 0);
    assert_eq!(pending.take("first", 1), None);
    assert_eq!(pending.take("second", 1), Some(2));
    assert_eq!(pending.take("third", 1), Some(3));
}

#[test]
fn a_sign_in_is_taken_once_and_never_after_it_ends() {
    let pending = Pending::new(10, 10);
    pending.put("late".into(), address(1), ((), 100), 0);
    pending.put("once".into(), address(1), ((), 100), 0);
    assert_eq!(pending.take("late", 100), None);
    assert_eq!(pending.take("once", 50), Some(()));
    assert_eq!(pending.take("once", 50), None);
}
