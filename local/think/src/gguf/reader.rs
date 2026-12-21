use super::Meta;
use std::fs::File;
use std::io::{BufReader, Read};

const MOST_TEXT: u64 = 1 << 24;

pub struct Reader<'a> {
    inner: BufReader<&'a File>,
    offset: u64,
}

impl<'a> Reader<'a> {
    pub fn new(file: &'a File) -> Reader<'a> {
        Reader {
            inner: BufReader::with_capacity(1 << 20, file),
            offset: 0,
        }
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut out = [0; N];
        self.inner
            .read_exact(&mut out)
            .map_err(|error| format!("the model file ended early ({error}); download it again"))?;
        self.offset += N as u64;
        Ok(out)
    }

    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub fn text(&mut self) -> Result<String, String> {
        let length = self.u64()?;
        if length > MOST_TEXT {
            return Err("the model file holds a broken text; download it again".to_string());
        }
        let mut out = vec![0; length as usize];
        self.inner
            .read_exact(&mut out)
            .map_err(|error| format!("the model file ended early ({error}); download it again"))?;
        self.offset += length;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    pub fn meta(&mut self, kind: u32) -> Result<Meta, String> {
        let value = match kind {
            0 => Meta::Whole(self.array::<1>()?[0].into()),
            1 => Meta::Whole(i8::from_le_bytes(self.array()?).into()),
            2 => Meta::Whole(u16::from_le_bytes(self.array()?).into()),
            3 => Meta::Whole(i16::from_le_bytes(self.array()?).into()),
            4 => Meta::Whole(self.u32()?.into()),
            5 => Meta::Whole(i32::from_le_bytes(self.array()?).into()),
            6 => Meta::Real(f32::from_le_bytes(self.array()?).into()),
            7 => Meta::Flag(self.array::<1>()?[0] != 0),
            8 => Meta::Text(self.text()?),
            9 => self.list()?,
            10 => Meta::Whole(self.u64()?.into()),
            11 => Meta::Whole(i64::from_le_bytes(self.array()?).into()),
            12 => Meta::Real(f64::from_le_bytes(self.array()?)),
            _ => {
                return Err(format!(
                    "the model file holds a value of kind {kind}; download it again"
                ));
            }
        };
        Ok(value)
    }

    fn list(&mut self) -> Result<Meta, String> {
        let kind = self.u32()?;
        let count = self.u64()?;
        let mut values = Vec::with_capacity(count.min(1 << 20) as usize);
        for _ in 0..count {
            values.push(self.meta(kind)?);
        }
        Ok(Meta::List(values))
    }

    pub fn tensor(&mut self) -> Result<(String, Vec<usize>, u32, u64), String> {
        let name = self.text()?;
        let dims = self.u32()?;
        let mut shape = Vec::new();
        for _ in 0..dims {
            shape.push(self.u64()? as usize);
        }
        let code = self.u32()?;
        let offset = self.u64()?;
        Ok((name, shape, code, offset))
    }
}
