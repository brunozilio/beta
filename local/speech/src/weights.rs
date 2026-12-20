use json::Value;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const LONGEST_HEADER: u64 = 16 << 20;
const WORD: usize = 4;

struct Place {
    shape: Vec<usize>,
    start: u64,
    bytes: usize,
}

pub struct Weights {
    path: PathBuf,
    file: File,
    places: HashMap<String, Place>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Array {
    pub shape: Vec<usize>,
    pub values: Vec<f32>,
}

fn place(value: &Value, base: u64, length: u64) -> Option<Place> {
    let numbers = |key: &str| -> Option<Vec<u64>> {
        let items = value.get(key)?.as_array()?.iter();
        items
            .map(|item| {
                item.as_f64()
                    .filter(|number| *number >= 0.0)
                    .map(|number| number as u64)
            })
            .collect()
    };
    let offsets = numbers("data_offsets")?;
    let [from, to] = offsets[..] else {
        return None;
    };
    let shape: Vec<usize> = numbers("shape")?
        .into_iter()
        .map(|side| usize::try_from(side).ok())
        .collect::<Option<_>>()?;
    let count = shape
        .iter()
        .try_fold(WORD, |all, side| all.checked_mul(*side))?;
    let start = base.checked_add(from)?;
    let fits = to.checked_sub(from)? == count as u64 && base.checked_add(to)? <= length;
    let plain = value.get("dtype")?.as_str()? == "F32";
    (fits && plain).then_some(Place {
        shape,
        start,
        bytes: count,
    })
}

impl Weights {
    pub fn open(path: &Path) -> Result<Self, String> {
        let shown = path.display();
        let failed = |error: std::io::Error| {
            format!("could not read {shown}: {error}; download the voice again")
        };
        let mut file = File::open(path).map_err(failed)?;
        let length = file.metadata().map_err(failed)?.len();
        let mut size = [0; 8];
        file.read_exact(&mut size).map_err(failed)?;
        let size = u64::from_le_bytes(size);
        let broken = || format!("{shown} is not a whole weights file; download the voice again");
        if size > LONGEST_HEADER || size + 8 > length {
            return Err(broken());
        }
        let mut header = vec![0; size as usize];
        file.read_exact(&mut header).map_err(failed)?;
        let header = String::from_utf8(header).map_err(|_| broken())?;
        let header = json::parse(&header)?;
        let mut places = HashMap::new();
        for (name, value) in header.as_object().ok_or_else(broken)? {
            if name != "__metadata__" {
                let found = place(value, size + 8, length).ok_or_else(broken)?;
                places.insert(name.clone(), found);
            }
        }
        Ok(Weights {
            path: path.to_path_buf(),
            file,
            places,
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.places.contains_key(name)
    }

    pub fn array(&self, name: &str) -> Result<Array, String> {
        let shown = self.path.display();
        let place = self
            .places
            .get(name)
            .ok_or_else(|| format!("{shown} has no {name}; download the voice again"))?;
        let mut bytes = vec![0; place.bytes];
        let mut file = &self.file;
        file.seek(SeekFrom::Start(place.start))
            .and_then(|_| file.read_exact(&mut bytes))
            .map_err(|error| format!("could not read {name} of {shown}: {error}"))?;
        let (words, _) = bytes.as_chunks::<WORD>();
        Ok(Array {
            shape: place.shape.clone(),
            values: words.iter().map(|word| f32::from_le_bytes(*word)).collect(),
        })
    }

    pub fn shaped(&self, name: &str, shape: &[usize]) -> Result<Vec<f32>, String> {
        let found = self.array(name)?;
        match found.shape == shape {
            true => Ok(found.values),
            false => Err(format!(
                "{name} is {:?}, not {shape:?}; this is not the voice model expected",
                found.shape
            )),
        }
    }
}

#[cfg(test)]
mod tests;
