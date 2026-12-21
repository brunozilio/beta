use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

pub struct Merges {
    pairs: HashMap<(u32, u32), (u32, u32)>,
}

struct Symbol {
    id: u32,
    before: Option<usize>,
    after: Option<usize>,
    gone: bool,
}

fn id(words: &HashMap<String, u32>, word: &str, rank: usize, line: &str) -> Result<u32, String> {
    words.get(word).copied().ok_or_else(|| {
        format!(
            "merge {rank} ({line:?}) names {word:?}, which the vocabulary lacks; \
             read tokenizer.ggml.tokens and tokenizer.ggml.merges from the same GGUF"
        )
    })
}

impl Merges {
    pub fn new(lines: &[String], words: &HashMap<String, u32>) -> Result<Self, String> {
        let mut pairs = HashMap::with_capacity(lines.len());
        for (rank, line) in lines.iter().enumerate() {
            let Some((left, right)) = line.split_once(' ') else {
                return Err(format!(
                    "merge {rank} ({line:?}) is not two tokens apart by a space; \
                     pass the strings of tokenizer.ggml.merges as they are"
                ));
            };
            let joined = id(words, &format!("{left}{right}"), rank, line)?;
            let key = (id(words, left, rank, line)?, id(words, right, rank, line)?);
            pairs.insert(key, (rank as u32, joined));
        }
        Ok(Merges { pairs })
    }

    fn rank(&self, symbols: &[Symbol], at: usize) -> Option<(u32, u32)> {
        let symbol = symbols.get(at)?;
        let after = symbols.get(symbol.after?)?;
        self.pairs.get(&(symbol.id, after.id)).copied()
    }

    pub fn apply(&self, ids: &[u32]) -> Vec<u32> {
        let mut symbols: Vec<Symbol> = ids
            .iter()
            .enumerate()
            .map(|(at, id)| Symbol {
                id: *id,
                before: at.checked_sub(1),
                after: (at + 1 < ids.len()).then_some(at + 1),
                gone: false,
            })
            .collect();
        let mut queue = BinaryHeap::new();
        let offer = |symbols: &[Symbol], queue: &mut BinaryHeap<_>, at: usize| {
            if let Some((rank, _)) = self.rank(symbols, at) {
                queue.push(Reverse((rank, at)));
            }
        };
        for at in 0..symbols.len() {
            offer(&symbols, &mut queue, at);
        }
        while let Some(Reverse((rank, at))) = queue.pop() {
            let Some((found, joined)) = self.rank(&symbols, at) else {
                continue;
            };
            if found != rank || symbols[at].gone {
                continue;
            }
            let Some(next) = symbols[at].after else {
                continue;
            };
            let after = symbols[next].after;
            symbols[next].gone = true;
            symbols[at].id = joined;
            symbols[at].after = after;
            if let Some(after) = after {
                symbols[after].before = Some(at);
            }
            if let Some(before) = symbols[at].before {
                offer(&symbols, &mut queue, before);
            }
            offer(&symbols, &mut queue, at);
        }
        symbols
            .iter()
            .filter(|symbol| !symbol.gone)
            .map(|symbol| symbol.id)
            .collect()
    }
}
