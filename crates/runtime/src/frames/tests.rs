use super::Framer;
use sdk::{Frame, Framing};

fn sse(event: &str, data: &str) -> Frame {
    Frame::Sse {
        event: event.to_string(),
        data: data.to_string(),
    }
}

fn binary(name: &str, value: &str, payload: &str) -> Vec<u8> {
    let mut head = vec![name.len() as u8];
    head.extend(name.bytes());
    head.push(7);
    head.extend((value.len() as u16).to_be_bytes());
    head.extend(value.bytes());
    let total = 12 + head.len() + payload.len() + 4;
    let mut out = (total as u32).to_be_bytes().to_vec();
    out.extend((head.len() as u32).to_be_bytes());
    out.extend([0; 4]);
    out.extend(head);
    out.extend(payload.bytes());
    out.extend([0; 4]);
    out
}

fn fed(framing: Framing, bytes: &[u8], size: usize) -> Result<Vec<Frame>, String> {
    let mut framer = Framer::new(framing);
    let mut frames = Vec::new();
    for chunk in bytes.chunks(size) {
        frames.extend(framer.push(chunk)?);
    }
    frames.extend(framer.finish()?);
    Ok(frames)
}

#[test]
fn sse_frames_are_the_same_however_the_bytes_are_cut() {
    let text = "event: a\r\ndata: one\r\ndata: two\r\n\r\n: ping\n\ndata: {\"x\":\"é\"}\n\n";
    let whole = fed(Framing::Sse, text.as_bytes(), usize::MAX).unwrap();
    assert_eq!(whole, vec![sse("a", "one\ntwo"), sse("", "{\"x\":\"é\"}")]);
    for size in 1..8 {
        assert_eq!(fed(Framing::Sse, text.as_bytes(), size).unwrap(), whole);
    }
}

#[test]
fn sse_keeps_a_last_event_that_has_no_blank_line_after_it() {
    let frames = fed(Framing::Sse, b"data: tail", 3).unwrap();
    assert_eq!(frames, vec![sse("", "tail")]);
}

#[test]
fn ndjson_gives_one_frame_per_line_and_rejects_a_broken_line() {
    let frames = fed(Framing::Ndjson, b"{\"a\":1}\n\n{\"a\":2}", 4).unwrap();
    assert_eq!(frames.len(), 2);
    assert!(fed(Framing::Ndjson, b"{oops\n", 64).is_err());
}

#[test]
fn binary_messages_are_read_across_chunk_borders() {
    let mut bytes = binary(":event-type", "chunk", "{\"n\":1}");
    bytes.extend(binary(":event-type", "end", ""));
    let expected = vec![
        Frame::Binary {
            headers: vec![(":event-type".to_string(), "chunk".to_string())],
            payload: "{\"n\":1}".to_string(),
        },
        Frame::Binary {
            headers: vec![(":event-type".to_string(), "end".to_string())],
            payload: String::new(),
        },
    ];
    for size in [1, 5, 13, usize::MAX] {
        assert_eq!(fed(Framing::Binary, &bytes, size).unwrap(), expected);
    }
}

#[test]
fn binary_stream_that_stops_mid_message_is_an_error() {
    let bytes = binary("a", "b", "payload");
    let cut = &bytes[..bytes.len() - 3];
    assert!(fed(Framing::Binary, cut, 64).is_err());
}

#[test]
fn binary_lengths_that_lie_are_rejected_instead_of_trusted() {
    let mut huge = vec![0xff, 0xff, 0xff, 0xff];
    huge.extend([0; 12]);
    assert!(fed(Framing::Binary, &huge, 64).is_err());
    let mut short_header = binary("name", "value", "");
    short_header[12] = 200;
    assert!(fed(Framing::Binary, &short_header, 64).is_err());
}
