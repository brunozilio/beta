use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

pub struct Tensor {
    pub shape: Vec<usize>,
    start: u64,
    bytes: usize,
}

pub struct Tensors {
    file: File,
    names: Vec<(String, Tensor)>,
}

fn broken(path: &Path) -> String {
    format!(
        "{} is not a whole draft file; download it again",
        path.display()
    )
}

fn tensor(value: &json::Value, base: u64) -> Option<Tensor> {
    if value.get("dtype")?.as_str()? != "BF16" {
        return None;
    }
    let shape = value.get("shape")?.as_array()?;
    let shape: Vec<usize> = shape
        .iter()
        .map(|side| side.as_f64().map(|side| side as usize))
        .collect::<Option<_>>()?;
    let offsets = value.get("data_offsets")?.as_array()?;
    let start = offsets.first()?.as_f64()? as u64;
    let end = offsets.get(1)?.as_f64()? as u64;
    Some(Tensor {
        shape,
        start: base + start,
        bytes: usize::try_from(end.checked_sub(start)?).ok()?,
    })
}

impl Tensors {
    pub fn open(path: &Path) -> Result<Tensors, String> {
        let file = File::open(path)
            .map_err(|error| format!("{}: {error}; download the draft again", path.display()))?;
        let mut size = [0; 8];
        file.read_exact_at(&mut size, 0).map_err(|_| broken(path))?;
        let length = usize::try_from(u64::from_le_bytes(size)).map_err(|_| broken(path))?;
        let mut header = vec![0; length];
        file.read_exact_at(&mut header, 8)
            .map_err(|_| broken(path))?;
        let text = String::from_utf8(header).map_err(|_| broken(path))?;
        let value = json::parse(&text).map_err(|_| broken(path))?;
        let base = 8 + length as u64;
        let mut names = Vec::new();
        for (name, entry) in value.as_object().ok_or_else(|| broken(path))? {
            if let Some(tensor) = tensor(entry, base) {
                names.push((name.clone(), tensor));
            }
        }
        Ok(Tensors { file, names })
    }

    pub fn find(&self, name: &str) -> Result<&Tensor, String> {
        self.names
            .iter()
            .find(|(each, _)| each == name)
            .map(|(_, tensor)| tensor)
            .ok_or_else(|| format!("the draft lacks {name}; download it again"))
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let tensor = self.find(name)?;
        let mut bytes = vec![0; tensor.bytes];
        self.file
            .read_exact_at(&mut bytes, tensor.start)
            .map_err(|error| format!("reading {name}: {error}; download the draft again"))?;
        Ok(bytes)
    }

    pub fn row(&self, name: &str, row: usize, into: &mut [u8]) -> Result<(), String> {
        let tensor = self.find(name)?;
        let at = tensor.start + (row * into.len()) as u64;
        if (row + 1) * into.len() > tensor.bytes {
            return Err(format!("{name} has no row {row}; download the draft again"));
        }
        self.file
            .read_exact_at(into, at)
            .map_err(|error| format!("reading {name}: {error}; download the draft again"))
    }
}
