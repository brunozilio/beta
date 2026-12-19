use super::{Item, first, whole};

fn text(text: &str) -> Item {
    Item::Text(text.to_string())
}

#[test]
fn the_kinds_an_authenticator_sends_are_read() {
    assert_eq!(whole(&[0x17]), Some(Item::Whole(23)));
    assert_eq!(whole(&[0x19, 1, 0]), Some(Item::Whole(256)));
    assert_eq!(whole(&[0x26]), Some(Item::Whole(-7)));
    assert_eq!(whole(&[0x39, 1, 0]), Some(Item::Whole(-257)));
    assert_eq!(whole(&[0x42, 1, 2]), Some(Item::Bytes(vec![1, 2])));
    assert_eq!(whole(&[0x62, b'o', b'k']), Some(text("ok")));
    let list = Item::List(vec![Item::Simple(21), Item::Simple(22)]);
    assert_eq!(whole(&[0x82, 0xf5, 0xf6]), Some(list));
    let map = whole(&[0xa2, 1, 2, 0x61, b'a', 0x41, 9]).unwrap();
    assert_eq!(map.get(&Item::Whole(1)), Some(&Item::Whole(2)));
    assert_eq!(map.get(&text("a")).unwrap().bytes(), Some(&[9u8][..]));
    assert_eq!(map.get(&text("b")), None);
}

#[test]
fn what_follows_is_handed_back_or_refused() {
    assert_eq!(first(&[1, 2]), Some((Item::Whole(1), &[2u8][..])));
    assert_eq!(whole(&[1, 2]), None);
}

#[test]
fn cut_endless_huge_and_repeated_items_are_refused() {
    for wrong in [
        &[][..],
        &[0x18],
        &[0x42, 1],
        &[0x5f, 0x41, 1, 0xff],
        &[0x9f, 1, 0xff],
        &[0xbf, 0xff],
        &[0xff],
        &[0x1c],
        &[0xc0, 1],
        &[0xf9, 0, 0],
        &[0x61, 0xff],
        &[0xa2, 1, 1, 1, 2],
        &[0x9b, 255, 255, 255, 255, 255, 255, 255, 255],
        &[0xbb, 0, 0, 0, 1, 0, 0, 0, 0],
        &[0x5b, 127, 255, 255, 255, 255, 255, 255, 255, 1],
        &[0x1b, 255, 255, 255, 255, 255, 255, 255, 255],
    ] {
        assert_eq!(first(wrong), None, "{wrong:?}");
    }
    assert_eq!(whole(&[vec![0x81; 100_000], vec![1]].concat()), None);
    assert_eq!(whole(&[vec![0x99, 1, 44], vec![1; 300]].concat()), None);
}

#[test]
fn no_bytes_at_all_make_it_fail_otherwise_than_by_refusing() {
    let mut seed = 7u64;
    for _ in 0..20_000 {
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as u8
        };
        let length = usize::from(next() % 40);
        let bytes: Vec<u8> = (0..length).map(|_| next()).collect();
        if let Some((_, rest)) = first(&bytes) {
            assert!(rest.len() < bytes.len());
        }
    }
}
