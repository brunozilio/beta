use super::*;

#[test]
fn hashes_with_fnv1a_128() {
    assert_eq!(fnv1a(b""), OFFSET);
    assert_eq!(
        format!("{:032x}", fnv1a(b"a")),
        "d228cb696f1a8caf78912b704e4a8964"
    );
    assert_eq!(
        format!("{:032x}", fnv1a(b"foobar")),
        "343e1662793c64bf6f0d3597ba446f18"
    );
}
