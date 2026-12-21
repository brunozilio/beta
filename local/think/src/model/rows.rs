use crate::gguf::{Gguf, Piece};
use crate::numbers::five_k;
use crate::scratch::WIDTH;
use std::collections::HashMap;
use std::collections::hash_map::Entry;

const KEPT: usize = 2048;

pub struct Rows {
    piece: Piece,
    known: HashMap<u32, Vec<f32>>,
}

impl Rows {
    pub fn new(piece: Piece) -> Rows {
        Rows {
            piece,
            known: HashMap::new(),
        }
    }

    pub fn row(&mut self, gguf: &Gguf, token: u32) -> Result<&[f32], String> {
        if self.known.len() >= KEPT && !self.known.contains_key(&token) {
            self.known.clear();
        }
        match self.known.entry(token) {
            Entry::Occupied(known) => Ok(known.into_mut()),
            Entry::Vacant(place) => {
                let row_bytes = self.piece.kind.row_bytes(WIDTH);
                let mut bytes = vec![0; row_bytes];
                gguf.read(&self.piece, token as usize * row_bytes, &mut bytes)?;
                Ok(place.insert(five_k(&bytes)))
            }
        }
    }
}
