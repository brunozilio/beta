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
mod tests;
