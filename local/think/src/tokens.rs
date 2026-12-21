mod bytes;
mod classes;
mod merge;
mod reading;
mod split;

use classes::Classes;
use merge::Merges;
use std::collections::HashMap;

pub use reading::Reading;

const CONTROL: i32 = 3;
const USER: i32 = 4;
const UNUSED: i32 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Template(String),
    Content(String),
}

pub struct Tokens {
    words: HashMap<String, u32>,
    merges: Merges,
    letters: [char; 256],
    singles: [u32; 256],
    pieces: Vec<Vec<u8>>,
    special: Vec<(String, u32)>,
    marked: Vec<bool>,
    classes: Classes,
}

fn special(kind: i32) -> bool {
    kind == CONTROL || kind == USER
}

impl Tokens {
    pub fn new(vocabulary: Vec<String>, merges: &[String], kinds: &[i32]) -> Result<Self, String> {
        if kinds.len() != vocabulary.len() {
            return Err(format!(
                "the vocabulary has {} tokens and {} token types; pass \
                 tokenizer.ggml.tokens and tokenizer.ggml.token_type of one GGUF",
                vocabulary.len(),
                kinds.len()
            ));
        }
        let letters = bytes::letters();
        let reverse = bytes::reverse(&letters);
        let mut pieces = Vec::with_capacity(vocabulary.len());
        let mut words = HashMap::with_capacity(vocabulary.len());
        let mut specials = Vec::new();
        for ((id, word), kind) in (0u32..).zip(vocabulary).zip(kinds.iter().copied()) {
            if special(kind) {
                pieces.push(word.as_bytes().to_vec());
                specials.push((word, id));
                continue;
            }
            pieces.push(bytes::unmapped(&word, &reverse));
            if kind != UNUSED {
                words.entry(word).or_insert(id);
            }
        }
        specials.sort_by_key(|(word, _)| std::cmp::Reverse(word.len()));
        let mut singles = [0; 256];
        for (single, letter) in singles.iter_mut().zip(letters) {
            *single = *words
                .get(letter.encode_utf8(&mut [0; 4]) as &str)
                .ok_or_else(|| {
                    format!(
                        "the vocabulary lacks the byte token {letter:?}; load a byte-level BPE GGUF"
                    )
                })?;
        }
        let marked = kinds.iter().map(|kind| special(*kind)).collect();
        Ok(Tokens {
            merges: Merges::new(merges, &words)?,
            words,
            letters,
            singles,
            pieces,
            special: specials,
            marked,
            classes: Classes::new(),
        })
    }

    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut ids = Vec::new();
        self.plain(text, &mut ids);
        ids
    }

    pub fn encode_template(&self, text: &str) -> Vec<u32> {
        self.encode_parts(&[Part::Template(text.to_string())])
    }

    pub fn encode_parts(&self, parts: &[Part]) -> Vec<u32> {
        let mut ids = Vec::new();
        let mut text = String::new();
        for part in parts {
            match part {
                Part::Content(content) => text.push_str(content),
                Part::Template(template) => self.template(template, &mut text, &mut ids),
            }
        }
        self.plain(&text, &mut ids);
        ids
    }

    pub fn special(&self, text: &str) -> Option<u32> {
        let found = self.special.iter().find(|(word, _)| word == text);
        found.map(|(_, id)| *id)
    }

    pub fn is_special(&self, id: u32) -> bool {
        self.marked.get(id as usize).copied().unwrap_or(false)
    }

    pub fn bytes(&self, id: u32) -> &[u8] {
        self.pieces.get(id as usize).map_or(&[], Vec::as_slice)
    }

    pub fn decode(&self, ids: &[u32]) -> String {
        let bytes: Vec<u8> = ids
            .iter()
            .flat_map(|id| self.bytes(*id).iter().copied())
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn template(&self, template: &str, text: &mut String, ids: &mut Vec<u32>) {
        let mut rest = template;
        while let Some((at, length, id)) = self.find_special(rest) {
            text.push_str(rest.get(..at).unwrap_or_default());
            self.plain(text, ids);
            text.clear();
            ids.push(id);
            rest = rest.get(at + length..).unwrap_or_default();
        }
        text.push_str(rest);
    }

    fn find_special(&self, text: &str) -> Option<(usize, usize, u32)> {
        text.char_indices().find_map(|(at, _)| {
            let rest = text.get(at..)?;
            let found = self
                .special
                .iter()
                .find(|(word, _)| rest.starts_with(word.as_str()));
            found.map(|(word, id)| (at, word.len(), *id))
        })
    }

    fn plain(&self, text: &str, ids: &mut Vec<u32>) {
        for piece in split::pieces(text, &self.classes) {
            let mapped: String = piece
                .bytes()
                .map(|byte| self.letters[byte as usize])
                .collect();
            if let Some(id) = self.words.get(&mapped) {
                ids.push(*id);
                continue;
            }
            let singles: Vec<u32> = piece
                .bytes()
                .map(|byte| self.singles[byte as usize])
                .collect();
            ids.extend(self.merges.apply(&singles));
        }
    }
}

#[cfg(test)]
mod tests;
