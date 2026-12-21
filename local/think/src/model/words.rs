use super::Model;
use crate::gguf::{Gguf, Meta};
use crate::reply::Sampling;
use crate::tokens::Tokens;
use std::path::Path;

fn list<'a>(gguf: &'a Gguf, key: &str) -> Result<&'a [Meta], String> {
    let list = gguf.meta(key).and_then(Meta::list);
    list.ok_or_else(|| format!("the model file lacks {key}; download it again"))
}

fn texts(gguf: &Gguf, key: &str) -> Result<Vec<String>, String> {
    list(gguf, key)?
        .iter()
        .map(|item| item.text().map(str::to_string))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("the model file holds a broken {key}; download it again"))
}

fn kinds(gguf: &Gguf, key: &str) -> Result<Vec<i32>, String> {
    list(gguf, key)?
        .iter()
        .map(|item| item.whole().and_then(|value| i32::try_from(value).ok()))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("the model file holds a broken {key}; download it again"))
}

pub fn tokens(path: &Path) -> Result<Tokens, String> {
    let gguf = Gguf::open(path)?;
    let vocabulary = texts(&gguf, "tokenizer.ggml.tokens")?;
    let merges = texts(&gguf, "tokenizer.ggml.merges")?;
    Tokens::new(
        vocabulary,
        &merges,
        &kinds(&gguf, "tokenizer.ggml.token_type")?,
    )
}

fn real(model: &Model, key: &str, otherwise: f32) -> f32 {
    match model.gguf.meta(key) {
        Some(Meta::Real(value)) => *value as f32,
        Some(Meta::Whole(value)) => *value as f32,
        _ => otherwise,
    }
}

impl Model {
    pub fn sampling(&self, seed: u64) -> Sampling {
        Sampling {
            temperature: real(self, "general.sampling.temp", 1.0),
            top_k: real(self, "general.sampling.top_k", 20.0) as usize,
            top_p: real(self, "general.sampling.top_p", 1.0),
            seed,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }
}
