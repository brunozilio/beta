use super::norm::Norm;
use crate::conv::{Conv, Layout};
use crate::ops;
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::{Array, Weights};

const LAYER: &str = "bert.encoder.albert_layer_groups.0.albert_layers.0";
const LAYERS: usize = 12;
const HEADS: usize = 12;
const LEAST: f32 = 1e-12;

pub struct Reader {
    words: Array,
    places: Array,
    kind: Vec<f32>,
    first: Norm,
    widen: Conv,
    asks: [Conv; 3],
    join: Conv,
    joined: Norm,
    grow: Conv,
    shrink: Conv,
    last: Norm,
    out: Conv,
}

impl Reader {
    pub fn load(machine: &Machine, weights: &Weights) -> Result<Self, String> {
        let conv = |name: &str| Conv::load(machine, weights, name, Layout::Plain);
        let within = |name: &str| conv(&format!("{LAYER}.{name}"));
        let norm = |name: &str| {
            let names = [format!("{name}.weight"), format!("{name}.bias")];
            Norm::load(machine, weights, [&names[0], &names[1]], LEAST)
        };
        let kinds = weights.array("bert.embeddings.token_type_embeddings.weight")?;
        let columns = kinds.shape.last().copied().unwrap_or_default();
        Ok(Reader {
            words: weights.array("bert.embeddings.word_embeddings.weight")?,
            places: weights.array("bert.embeddings.position_embeddings.weight")?,
            kind: kinds.values[..columns].to_vec(),
            first: norm("bert.embeddings.LayerNorm")?,
            widen: conv("bert.encoder.embedding_hidden_mapping_in")?,
            asks: [
                within("attention.query")?,
                within("attention.key")?,
                within("attention.value")?,
            ],
            join: within("attention.dense")?,
            joined: norm(&format!("{LAYER}.attention.LayerNorm"))?,
            grow: within("ffn")?,
            shrink: within("ffn_output")?,
            last: norm(&format!("{LAYER}.full_layer_layer_norm"))?,
            out: conv("bert_encoder")?,
        })
    }

    pub fn longest(&self) -> usize {
        self.places.shape.first().copied().unwrap_or_default()
    }

    fn embedded(&self, ids: &[u32]) -> Result<Vec<f32>, String> {
        let columns = self.kind.len();
        let mut all = Vec::with_capacity(ids.len() * columns);
        for (place, id) in ids.iter().enumerate() {
            let word = row(&self.words, *id as usize, columns)?;
            let place = row(&self.places, place, columns)?;
            let sums = word.iter().zip(place).zip(&self.kind);
            all.extend(sums.map(|((word, place), kind)| word + place + kind));
        }
        Ok(all)
    }

    pub fn run(&self, run: &Run, ids: &[u32]) -> Result<Tensor, String> {
        let embedded = self.embedded(ids)?;
        let x = run
            .machine()
            .tensor(&embedded, ids.len(), self.kind.len())?;
        let mut x = self.widen.same(run, &self.first.run(run, &x)?, 1)?;
        for _ in 0..LAYERS {
            let [q, k, v] = &self.asks;
            let asked = [
                &q.same(run, &x, 1)?,
                &k.same(run, &x, 1)?,
                &v.same(run, &x, 1)?,
            ];
            let found = ops::attention(run, asked, HEADS)?;
            let found = self.join.same(run, &found, 1)?;
            let found = self
                .joined
                .run(run, &ops::mix(run, (1.0, &found), (1.0, &x), x.rows)?)?;
            let grown = ops::gelu(run, &self.grow.same(run, &found, 1)?)?;
            let shrunk = self.shrink.same(run, &grown, 1)?;
            x = self
                .last
                .run(run, &ops::mix(run, (1.0, &shrunk), (1.0, &found), x.rows)?)?;
        }
        self.out.same(run, &x, 1)
    }
}

pub fn row(table: &Array, at: usize, columns: usize) -> Result<&[f32], String> {
    table
        .values
        .get(at * columns..(at + 1) * columns)
        .ok_or_else(|| format!("the voice has no entry {at}"))
}
