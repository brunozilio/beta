use json::Value;

const SEPARATOR: &[u8] = b"\r\n\r\n";
const LENGTH: &str = "content-length:";
const LARGEST: usize = 64 * 1024 * 1024;

pub fn encode(message: &Value) -> Vec<u8> {
    let body = message.to_json();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

#[derive(Default)]
pub struct Decoder {
    buffer: Vec<u8>,
}

fn length(head: &str) -> Result<usize, String> {
    let line = head
        .lines()
        .find(|line| line.to_ascii_lowercase().starts_with(LENGTH))
        .ok_or("the language server sent a message without Content-Length; check that its command speaks LSP over stdio")?;
    let size = line.get(LENGTH.len()..).unwrap_or("").trim();
    let size: usize = size
        .parse()
        .map_err(|_| format!("the language server sent the length `{size}`; restart it"))?;
    if size > LARGEST {
        return Err(format!(
            "the language server sent a message of {size} bytes; ask for something narrower"
        ));
    }
    Ok(size)
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    pub fn next(&mut self) -> Result<Option<Value>, String> {
        let Some(end) = self
            .buffer
            .windows(SEPARATOR.len())
            .position(|window| window == SEPARATOR)
        else {
            return Ok(None);
        };
        let head = String::from_utf8_lossy(self.buffer.get(..end).unwrap_or_default());
        let size = length(&head)?;
        let start = end + SEPARATOR.len();
        let Some(body) = self.buffer.get(start..start + size) else {
            return Ok(None);
        };
        let parsed = json::parse(&String::from_utf8_lossy(body));
        self.buffer.drain(..start + size);
        parsed
            .map(Some)
            .map_err(|error| format!("the language server sent invalid JSON ({error}); restart it"))
    }
}

#[cfg(test)]
mod tests {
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
}
