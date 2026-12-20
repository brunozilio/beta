use super::Admission;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

fn v4(last: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(203, 0, 113, last))
}

#[test]
fn one_address_cannot_take_more_than_its_share_of_the_readers() {
    let admission = Admission::new(10, 2);
    let first = admission.admit(v4(1)).unwrap();
    let _second = admission.admit(v4(1)).unwrap();
    assert!(admission.admit(v4(1)).is_none());
    assert!(admission.admit(v4(2)).is_some());
    drop(first);
    assert!(admission.admit(v4(1)).is_some());
}

#[test]
fn the_addresses_of_one_ipv6_network_share_one_share() {
    let admission = Admission::new(10, 1);
    let one = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 1, 2, 0, 0, 0, 1));
    let other = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 1, 2, 9, 9, 9, 9));
    let _held = admission.admit(one).unwrap();
    assert!(admission.admit(other).is_none());
    let mapped = IpAddr::V6(Ipv4Addr::new(203, 0, 113, 7).to_ipv6_mapped());
    let _mapped = admission.admit(mapped).unwrap();
    assert!(admission.admit(v4(7)).is_none());
}

#[test]
fn the_loopback_counts_only_against_the_whole() {
    let admission = Admission::new(3, 1);
    let local = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let held: Vec<_> = (0..3).map(|_| admission.admit(local).unwrap()).collect();
    assert!(admission.admit(local).is_none());
    assert!(admission.admit(v4(1)).is_none());
    drop(held);
    assert!(admission.admit(v4(1)).is_some());
}
