mod reader;

use reader::Reader;
use std::collections::HashMap;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"GGUF";
const ALIGNMENT: u64 = 32;

#[derive(Debug, Clone, PartialEq)]
pub enum Meta {
    Whole(i128),
    Real(f64),
    Flag(bool),
    Text(String),
    List(Vec<Meta>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    F32,
    F16,
    Bf16,
    Q8,
    Q4K,
    Q5K,
    Q6K,
    Iq4Nl,
    Iq4Xs,
}

#[derive(Debug, Clone)]
pub struct Piece {
    pub kind: Kind,
    pub shape: Vec<usize>,
    file: usize,
    start: u64,
    pub bytes: usize,
}

pub struct Gguf {
    files: Vec<File>,
    meta: HashMap<String, Meta>,
    pieces: HashMap<String, Piece>,
}

impl Kind {
    fn from_code(code: u32) -> Result<Kind, String> {
        let kind = match code {
            0 => Kind::F32,
            1 => Kind::F16,
            8 => Kind::Q8,
            12 => Kind::Q4K,
            13 => Kind::Q5K,
            14 => Kind::Q6K,
            20 => Kind::Iq4Nl,
            23 => Kind::Iq4Xs,
            30 => Kind::Bf16,
            _ => {
                return Err(format!(
                    "the model uses weight format {code}, which is not read here; download the file this program names"
                ));
            }
        };
        Ok(kind)
    }

    pub fn block(self) -> (usize, usize) {
        match self {
            Kind::F32 => (1, 4),
            Kind::F16 | Kind::Bf16 => (1, 2),
            Kind::Q8 => (32, 34),
            Kind::Q4K => (256, 144),
            Kind::Q5K => (256, 176),
            Kind::Q6K => (256, 210),
            Kind::Iq4Nl => (32, 18),
            Kind::Iq4Xs => (256, 136),
        }
    }

    pub fn row_bytes(self, columns: usize) -> usize {
        let (values, bytes) = self.block();
        columns / values * bytes
    }
}

impl Meta {
    pub fn whole(&self) -> Option<i128> {
        match self {
            Meta::Whole(value) => Some(*value),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Meta::Text(value) => Some(value),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&[Meta]> {
        match self {
            Meta::List(values) => Some(values),
            _ => None,
        }
    }
}

fn split_names(first: &Path) -> Vec<PathBuf> {
    let name = first.to_string_lossy();
    let Some(at) = name.rfind("-00001-of-") else {
        return vec![first.to_path_buf()];
    };
    let count = name[at + 10..]
        .get(..5)
        .and_then(|digits| digits.parse::<usize>().ok())
        .unwrap_or(1);
    (1..=count)
        .map(|index| {
            let part = format!("-{index:05}-of-{count:05}");
            PathBuf::from(format!("{}{}{}", &name[..at], part, &name[at + 15..]))
        })
        .collect()
}

impl Gguf {
    pub fn open(first: &Path) -> Result<Gguf, String> {
        let mut gguf = Gguf {
            files: Vec::new(),
            meta: HashMap::new(),
            pieces: HashMap::new(),
        };
        for path in split_names(first) {
            let file = File::open(&path).map_err(|error| {
                format!(
                    "{} could not be opened ({error}); download the model again",
                    path.display()
                )
            })?;
            let index = gguf.files.len();
            gguf.files.push(file);
            gguf.header(index)?;
        }
        Ok(gguf)
    }

    fn header(&mut self, index: usize) -> Result<(), String> {
        let file = self.files.get(index).ok_or("a model file went missing")?;
        let mut reader = Reader::new(file);
        if &reader.array::<4>()? != MAGIC {
            return Err("the model file is not a GGUF file; download it again".to_string());
        }
        let _version = reader.u32()?;
        let tensors = reader.u64()?;
        let entries = reader.u64()?;
        for _ in 0..entries {
            let key = reader.text()?;
            let kind = reader.u32()?;
            let value = reader.meta(kind)?;
            self.meta.insert(key, value);
        }
        let mut found = Vec::new();
        for _ in 0..tensors {
            found.push(reader.tensor()?);
        }
        let alignment = self
            .number("general.alignment")
            .unwrap_or(ALIGNMENT as usize) as u64;
        let base = reader.offset().next_multiple_of(alignment);
        for (name, dims, code, offset) in found {
            let kind = Kind::from_code(code)?;
            let count: usize = dims.iter().product();
            let bytes = count / kind.block().0 * kind.block().1;
            let piece = Piece {
                kind,
                shape: dims,
                file: index,
                start: base + offset,
                bytes,
            };
            self.pieces.insert(name, piece);
        }
        Ok(())
    }

    pub fn meta(&self, key: &str) -> Option<&Meta> {
        self.meta.get(key)
    }

    pub fn number(&self, key: &str) -> Option<usize> {
        self.meta(key)?
            .whole()
            .and_then(|value| usize::try_from(value).ok())
    }

    pub fn piece(&self, name: &str) -> Result<&Piece, String> {
        self.pieces
            .get(name)
            .ok_or_else(|| format!("the model file has no tensor {name}; download the model again"))
    }

    pub fn read(&self, piece: &Piece, at: usize, into: &mut [u8]) -> Result<(), String> {
        let file = self
            .files
            .get(piece.file)
            .ok_or("a model file went missing")?;
        if at + into.len() > piece.bytes {
            return Err("a read went past the end of a tensor".to_string());
        }
        file.read_exact_at(into, piece.start + at as u64)
            .map_err(|error| {
                format!("the model file could not be read ({error}); download it again")
            })
    }
}

#[cfg(test)]
mod tests;
