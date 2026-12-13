use super::*;
use json::parse;

#[test]
fn a_message_is_framed_with_its_length_in_bytes() {
    let message = parse(r#"{"text":"é"}"#).unwrap();
    let framed = String::from_utf8(encode(&message)).unwrap();
    assert_eq!(framed, "Content-Length: 13\r\n\r\n{\"text\":\"é\"}");
}

#[test]
fn messages_split_and_joined_across_reads_come_out_whole_and_in_order() {
    let first = encode(&parse(r#"{"id":1}"#).unwrap());
    let second = encode(&parse(r#"{"id":2}"#).unwrap());
    let joined = [first, second].concat();
    let mut decoder = Decoder::default();
    decoder.push(&joined[..5]);
    assert_eq!(decoder.next(), Ok(None));
    decoder.push(&joined[5..30]);
    assert_eq!(decoder.next(), Ok(Some(parse(r#"{"id":1}"#).unwrap())));
    assert_eq!(decoder.next(), Ok(None));
    decoder.push(&joined[30..]);
    assert_eq!(decoder.next(), Ok(Some(parse(r#"{"id":2}"#).unwrap())));
    assert_eq!(decoder.next(), Ok(None));
}

#[test]
fn other_headers_and_any_case_are_accepted() {
    let mut decoder = Decoder::default();
    decoder.push(b"content-type: application/json\r\ncontent-length: 2\r\n\r\n{}");
    assert_eq!(decoder.next(), Ok(Some(parse("{}").unwrap())));
}

#[test]
fn a_frame_without_a_length_or_with_bad_json_is_an_error() {
    let mut decoder = Decoder::default();
    decoder.push(b"Server started\r\n\r\n");
    assert!(decoder.next().unwrap_err().contains("Content-Length"));
    let mut decoder = Decoder::default();
    decoder.push(b"Content-Length: 3\r\n\r\n{x}");
    assert!(decoder.next().unwrap_err().contains("invalid JSON"));
    let mut decoder = Decoder::default();
    decoder.push(b"Content-Length: 999999999999\r\n\r\n");
    assert!(decoder.next().unwrap_err().contains("narrower"));
}
