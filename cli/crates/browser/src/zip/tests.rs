use super::*;

#[test]
fn the_checksum_is_the_one_every_zip_reader_expects() {
    assert_eq!(checksum(b"123456789"), 0xcbf4_3926);
}

#[test]
fn an_archive_lists_each_file_where_it_starts() {
    let files = [
        ("a/one".to_string(), b"first".to_vec()),
        ("a/two".to_string(), b"second".to_vec()),
    ];
    let archive = stored(&files);
    let word = |at: usize| u32::from_le_bytes(archive[at..at + 4].try_into().unwrap());
    let end = archive.len() - 22;
    assert_eq!(word(end), END);
    let listed = word(end + 16) as usize;
    assert_eq!(word(listed), CENTRAL);
    let second = listed + 46 + "a/one".len();
    assert_eq!(word(second), CENTRAL);
    let starts = word(second + 42) as usize;
    assert_eq!(word(starts), LOCAL);
    assert!(
        archive[starts..].starts_with(&[&archive[starts..starts + 30], b"a/twosecond"].concat())
    );
}
