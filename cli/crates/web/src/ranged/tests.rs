use super::{part, sent};
use crate::board::Answer;
use std::io::Read;
use std::net::{TcpListener, TcpStream};

fn video() -> Answer {
    Answer {
        status: 200,
        kind: "video/mp4",
        body: b"0123456789".to_vec(),
        lasting: false,
    }
}

#[test]
fn a_part_of_a_video_is_what_the_range_names_and_one_past_its_end_is_refused() {
    let answer = video();
    for (range, status, body) in [
        ("bytes=0-1", 206, "01"),
        ("bytes=7-", 206, "789"),
        ("bytes=-3", 206, "789"),
        ("bytes=8-99", 206, "89"),
        ("bytes=10-", 416, ""),
        ("bytes=-0", 416, ""),
        ("bytes=5-2", 200, "0123456789"),
        ("bytes=0-1,4-5", 200, "0123456789"),
        ("items=0-1", 200, "0123456789"),
    ] {
        let (got, _, sent) = part(&answer, Some(range));
        assert_eq!((got, sent), (status, body.as_bytes()), "{range}");
    }
    assert_eq!(part(&answer, None).0, 200);
    let told = part(&answer, Some("bytes=2-4")).1;
    assert_eq!(told, "Content-Range: bytes 2-4/10\r\n");
}

fn heard(answer: &Answer) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut asking = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    sent(listener.accept().unwrap().0, answer, Some("bytes=1-2"));
    let mut told = String::new();
    asking.read_to_string(&mut told).unwrap();
    told
}

#[test]
fn only_a_video_is_answered_in_parts_and_the_page_may_play_it() {
    let told = heard(&video());
    assert!(told.starts_with("HTTP/1.1 206 "), "{told}");
    assert!(told.contains("Accept-Ranges: bytes\r\n") && told.ends_with("\r\n\r\n12"));
    assert!(told.contains("media-src 'self'"), "{told}");
    let picture = Answer {
        kind: "image/png",
        ..video()
    };
    let told = heard(&picture);
    assert!(told.starts_with("HTTP/1.1 200 ") && told.ends_with("0123456789"));
    assert!(!told.contains("Accept-Ranges"), "{told}");
}
