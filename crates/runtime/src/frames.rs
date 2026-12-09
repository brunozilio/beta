use sdk::{Frame, Framing};

const LARGEST: usize = 16 << 20;
const PRELUDE: usize = 12;
const CUT: &str = "the response stream was cut short; send the message again";
const INVALID: &str = "the response stream is not a valid event stream; send the message again";

pub struct Framer {
    framing: Framing,
    buffer: Vec<u8>,
    event: String,
    data: Vec<String>,
}

impl Framer {
    pub fn new(framing: Framing) -> Self {
        Framer {
            framing,
            buffer: Vec::new(),
            event: String::new(),
            data: Vec::new(),
        }
    }

    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Frame>, String> {
        self.buffer.extend_from_slice(bytes);
        match self.framing {
            Framing::Binary => self.messages(),
            Framing::Sse | Framing::Ndjson => self.lines(false),
        }
    }

    pub fn finish(&mut self) -> Result<Vec<Frame>, String> {
        match self.framing {
            Framing::Binary if self.buffer.is_empty() => Ok(Vec::new()),
            Framing::Binary => Err(CUT.to_string()),
            Framing::Sse | Framing::Ndjson => self.lines(true),
        }
    }

    fn lines(&mut self, end: bool) -> Result<Vec<Frame>, String> {
        let mut frames = Vec::new();
        if let Some(last) = self.buffer.iter().rposition(|byte| *byte == b'\n') {
            let mut whole: Vec<u8> = self.buffer.drain(..=last).collect();
            whole.pop();
            for line in whole.split(|byte| *byte == b'\n') {
                self.line(line, &mut frames)?;
            }
        }
        if end {
            let rest = std::mem::take(&mut self.buffer);
            if !rest.is_empty() {
                self.line(&rest, &mut frames)?;
            }
            self.line(b"", &mut frames)?;
        }
        Ok(frames)
    }

    fn line(&mut self, bytes: &[u8], frames: &mut Vec<Frame>) -> Result<(), String> {
        let text = String::from_utf8_lossy(bytes);
        let line = text.strip_suffix('\r').unwrap_or(&text);
        match self.framing {
            Framing::Ndjson if line.trim().is_empty() => {}
            Framing::Ndjson => frames.push(Frame::Json(json::parse(line).map_err(|_| INVALID)?)),
            Framing::Sse | Framing::Binary => self.field(line, frames),
        }
        Ok(())
    }

    fn field(&mut self, line: &str, frames: &mut Vec<Frame>) {
        if line.is_empty() {
            if !self.data.is_empty() {
                frames.push(Frame::Sse {
                    event: std::mem::take(&mut self.event),
                    data: self.data.join("\n"),
                });
                self.data.clear();
            }
            self.event.clear();
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (name, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match name {
            "event" => self.event = value.to_string(),
            "data" => self.data.push(value.to_string()),
            _ => {}
        }
    }

    fn messages(&mut self) -> Result<Vec<Frame>, String> {
        let mut frames = Vec::new();
        let mut at = 0;
        while let Some((frame, length)) = message(self.buffer.get(at..).unwrap_or_default())? {
            frames.push(frame);
            at += length;
        }
        self.buffer.drain(..at);
        Ok(frames)
    }
}

fn word(bytes: &[u8], at: usize) -> Option<usize> {
    let four: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(four)).ok()
}

fn message(bytes: &[u8]) -> Result<Option<(Frame, usize)>, String> {
    if bytes.len() < PRELUDE {
        return Ok(None);
    }
    let (Some(total), Some(head)) = (word(bytes, 0), word(bytes, 4)) else {
        return Ok(None);
    };
    if total > LARGEST || total < PRELUDE + head + 4 {
        return Err(INVALID.to_string());
    }
    let Some(whole) = bytes.get(..total) else {
        return Ok(None);
    };
    let headers = header_pairs(whole.get(PRELUDE..PRELUDE + head).unwrap_or_default())?;
    let payload = whole.get(PRELUDE + head..total - 4).unwrap_or_default();
    let payload = String::from_utf8_lossy(payload).into_owned();
    Ok(Some((Frame::Binary { headers, payload }, total)))
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let piece = self.bytes.get(self.at..self.at + count).ok_or(INVALID)?;
        self.at += count;
        Ok(piece)
    }

    fn length(&mut self, width: usize) -> Result<usize, String> {
        let piece = self.take(width)?;
        Ok(piece
            .iter()
            .fold(0, |sum, byte| sum << 8 | usize::from(*byte)))
    }
}

fn header_pairs(bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    let mut cursor = Cursor { bytes, at: 0 };
    let mut pairs = Vec::new();
    while cursor.at < bytes.len() {
        let name_length = cursor.length(1)?;
        let name = String::from_utf8_lossy(cursor.take(name_length)?).into_owned();
        let kind = cursor.length(1)?;
        let width = match kind {
            0 | 1 => 0,
            2 => 1,
            3 => 2,
            4 => 4,
            5 | 8 => 8,
            9 => 16,
            6 | 7 => cursor.length(2)?,
            _ => return Err(INVALID.to_string()),
        };
        let value = cursor.take(width)?;
        if kind == 7 {
            pairs.push((name, String::from_utf8_lossy(value).into_owned()));
        }
    }
    Ok(pairs)
}

#[cfg(test)]
mod tests {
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
}
