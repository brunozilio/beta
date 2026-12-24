use super::{INPUT, OUTPUT, read, send};

#[test]
fn what_is_sent_is_read_back_piece_by_piece() {
    let mut line = Vec::new();
    send(&mut line, OUTPUT, b"one").unwrap();
    send(&mut line, INPUT, b"").unwrap();
    let mut line = line.as_slice();
    assert_eq!(read(&mut line).unwrap(), (OUTPUT, b"one".to_vec()));
    assert_eq!(read(&mut line).unwrap(), (INPUT, Vec::new()));
    assert!(read(&mut line).is_err());
}

#[test]
fn a_piece_that_says_it_is_huge_is_refused_before_it_is_read() {
    let line = [OUTPUT, 255, 255, 255, 255];
    assert!(read(&mut line.as_slice()).is_err());
}
