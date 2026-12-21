use super::RANK;
use super::file::Tensors;
use super::pack::widen;
use std::collections::HashMap;
use std::collections::hash_map::Entry;

const KEPT: usize = 16_384;

pub struct Book {
    name: &'static str,
    known: HashMap<u32, Vec<f32>>,
}

impl Book {
    pub fn new(name: &'static str) -> Book {
        Book {
            name,
            known: HashMap::new(),
        }
    }

    pub fn code(&mut self, tensors: &Tensors, token: u32) -> Result<&[f32], String> {
        if self.known.len() >= KEPT && !self.known.contains_key(&token) {
            self.known.clear();
        }
        match self.known.entry(token) {
            Entry::Occupied(known) => Ok(known.into_mut()),
            Entry::Vacant(place) => {
                let mut bytes = vec![0; RANK * 2];
                tensors.row(self.name, token as usize, &mut bytes)?;
                Ok(place.insert(widen(&bytes)))
            }
        }
    }
}
