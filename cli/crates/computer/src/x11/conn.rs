use super::wire::{Request, u16_at, u32_at};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(10);
const COOKIE: &[u8] = b"MIT-MAGIC-COOKIE-1";
const GENERIC: u8 = 35;
const LARGEST: usize = 256 * 1024 * 1024;

pub struct Conn {
    stream: UnixStream,
    pub root: u32,
    pub width: u16,
    pub height: u16,
    pub keycodes: (u8, u8),
    pub most_first: bool,
    base: u32,
    step: u32,
    made: u32,
    sequence: u16,
    pub events: VecDeque<[u8; 32]>,
    pub borrowed: Vec<u8>,
    pub dragged: Option<(u32, u16)>,
    pub redirected: HashSet<u32>,
    pub clean: HashMap<u32, ((u32, u32), Vec<u32>)>,
    atoms: HashMap<String, u32>,
    extensions: HashMap<&'static str, Option<u8>>,
}

fn padded(length: usize) -> usize {
    length.div_ceil(4) * 4
}

pub fn cookie(authority: &[u8], number: &str) -> Vec<u8> {
    let mut rest = authority;
    let take = |rest: &mut &[u8], count: usize| -> Option<Vec<u8>> {
        let (taken, left) = rest.split_at_checked(count)?;
        *rest = left;
        Some(taken.to_vec())
    };
    let counted = |rest: &mut &[u8]| -> Option<Vec<u8>> {
        let length = take(rest, 2)?;
        take(
            rest,
            usize::from(u16::from_be_bytes([length[0], length[1]])),
        )
    };
    while take(&mut rest, 2).is_some() {
        let fields: Option<Vec<Vec<u8>>> = (0..4).map(|_| counted(&mut rest)).collect();
        let Some(fields) = fields else {
            break;
        };
        let ours = fields[1].is_empty() || fields[1] == number.as_bytes();
        if ours && fields[2] == COOKIE {
            return fields[3].clone();
        }
    }
    Vec::new()
}

fn lost(error: std::io::Error) -> String {
    format!("the connection to the X server failed: {error}")
}

impl Conn {
    pub fn open(mut stream: UnixStream, cookie: &[u8]) -> Result<Conn, String> {
        stream.set_read_timeout(Some(PATIENCE)).map_err(lost)?;
        stream.set_write_timeout(Some(PATIENCE)).map_err(lost)?;
        let name: &[u8] = if cookie.is_empty() { b"" } else { COOKIE };
        let mut hello = vec![b'l', 0, 11, 0, 0, 0];
        hello.extend_from_slice(&(name.len() as u16).to_le_bytes());
        hello.extend_from_slice(&(cookie.len() as u16).to_le_bytes());
        hello.extend_from_slice(&[0, 0]);
        for part in [name, cookie] {
            hello.extend_from_slice(part);
            hello.resize(padded(hello.len()), 0);
        }
        stream.write_all(&hello).map_err(lost)?;
        let mut head = [0; 8];
        stream.read_exact(&mut head).map_err(lost)?;
        let mut body = vec![0; usize::from(u16_at(&head, 6)) * 4];
        stream.read_exact(&mut body).map_err(lost)?;
        if head[0] != 1 {
            let why = body.get(..usize::from(head[1])).unwrap_or_default();
            let why = String::from_utf8_lossy(why);
            return Err(format!(
                "the X server refused the connection: {}",
                why.trim()
            ));
        }
        let vendor = padded(usize::from(u16_at(&body, 16)));
        let formats = usize::from(body.get(21).copied().unwrap_or(0)) * 8;
        let screen = 32 + vendor + formats;
        if body.len() < screen + 40 {
            return Err("the X server reported no screen".to_string());
        }
        let mask = u32_at(&body, 8);
        Ok(Conn {
            stream,
            root: u32_at(&body, screen),
            width: u16_at(&body, screen + 20),
            height: u16_at(&body, screen + 22),
            keycodes: (body[26], body[27]),
            most_first: body[22] != 0,
            base: u32_at(&body, 4),
            step: mask.isolate_lowest_one(),
            made: 0,
            sequence: 0,
            events: VecDeque::new(),
            borrowed: Vec::new(),
            dragged: None,
            redirected: HashSet::new(),
            clean: HashMap::new(),
            atoms: HashMap::new(),
            extensions: HashMap::new(),
        })
    }

    pub fn new_id(&mut self) -> u32 {
        self.made += 1;
        self.base | (self.made.wrapping_mul(self.step))
    }

    pub fn send(&mut self, request: Request) -> Result<(), String> {
        self.sequence = self.sequence.wrapping_add(1);
        self.stream.write_all(&request.done()).map_err(lost)
    }

    fn packet(&mut self) -> Result<([u8; 32], Vec<u8>), String> {
        let mut head = [0; 32];
        self.stream.read_exact(&mut head).map_err(lost)?;
        let extra = match head[0] {
            1 | GENERIC => u32_at(&head, 4) as usize * 4,
            _ => 0,
        };
        if extra > LARGEST {
            return Err("the X server sent an answer too large to read".to_string());
        }
        let mut body = vec![0; extra];
        self.stream.read_exact(&mut body).map_err(lost)?;
        Ok((head, body))
    }

    pub fn ask(&mut self, request: Request) -> Result<Vec<u8>, String> {
        self.send(request)?;
        loop {
            let (head, body) = self.packet()?;
            let ours = u16_at(&head, 2) == self.sequence;
            match head[0] {
                0 if ours => return Err(format!("the X server answered error {}", head[1])),
                1 if ours => {
                    let mut reply = head.to_vec();
                    reply.extend(body);
                    return Ok(reply);
                }
                0 | 1 => {}
                _ => self.events.push_back(head),
            }
        }
    }

    pub fn event(&mut self) -> Result<[u8; 32], String> {
        if let Some(event) = self.events.pop_front() {
            return Ok(event);
        }
        loop {
            let (head, _) = self.packet()?;
            if head[0] > 1 {
                return Ok(head);
            }
        }
    }

    pub fn patient(&mut self, time: Option<Duration>) -> Result<(), String> {
        self.stream.set_read_timeout(time).map_err(lost)
    }

    pub fn flush(&mut self) -> Result<(), String> {
        self.ask(Request::new(43, 0)).map(|_| ())
    }

    pub fn atom(&mut self, name: &str) -> Result<u32, String> {
        if let Some(atom) = self.atoms.get(name) {
            return Ok(*atom);
        }
        let mut request = Request::new(16, 0);
        request.u16(name.len() as u16).u16(0).bytes(name.as_bytes());
        let atom = u32_at(&self.ask(request)?, 8);
        self.atoms.insert(name.to_string(), atom);
        Ok(atom)
    }

    pub fn extension(&mut self, name: &'static str) -> Result<Option<u8>, String> {
        if let Some(found) = self.extensions.get(name) {
            return Ok(*found);
        }
        let mut request = Request::new(98, 0);
        request.u16(name.len() as u16).u16(0).bytes(name.as_bytes());
        let reply = self.ask(request)?;
        let found = (reply.get(8) == Some(&1)).then(|| reply[9]);
        self.extensions.insert(name, found);
        Ok(found)
    }

    pub fn property(&mut self, window: u32, name: &str) -> Result<Vec<u8>, String> {
        Ok(self.typed_property(window, name)?.1)
    }

    pub fn typed_property(&mut self, window: u32, name: &str) -> Result<(u32, Vec<u8>), String> {
        let property = self.atom(name)?;
        let mut request = Request::new(20, 0);
        request.u32(window).u32(property).u32(0).u32(0).u32(1 << 20);
        let reply = self.ask(request)?;
        let unit = usize::from(reply.get(1).copied().unwrap_or(0)) / 8;
        let length = u32_at(&reply, 16) as usize * unit;
        let value = reply.get(32..32 + length).unwrap_or_default();
        Ok((u32_at(&reply, 8), value.to_vec()))
    }

    pub fn numbers(&mut self, window: u32, name: &str) -> Result<Vec<u32>, String> {
        let bytes = self.property(window, name)?;
        let (words, _) = bytes.as_chunks::<4>();
        Ok(words.iter().map(|word| u32::from_le_bytes(*word)).collect())
    }
}
