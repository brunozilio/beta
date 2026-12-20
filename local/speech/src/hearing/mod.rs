mod block;
mod encoder;
mod mel;
mod predictor;
mod shrink;
mod turns;

use crate::conv::Conv;
use crate::tensor::Machine;
use crate::weights::Weights;
use block::{MODEL, linear};
use encoder::Encoder;
use predictor::Predictor;
use std::path::Path;

pub use mel::RATE;
pub use shrink::Shrink;
pub use turns::{Heard, Turns};

const MODEL_FILE: &str = "model.safetensors";
const JOINED: usize = 640;
const MARK: char = '\u{2581}';

pub struct Ear {
    machine: Machine,
    encoder: Encoder,
    joint: Conv,
    predictor: Predictor,
    pieces: Vec<String>,
}

fn pieces(folder: &Path) -> Result<Vec<String>, String> {
    let path = folder.join("config.json");
    let shown = path.display();
    let text = std::fs::read_to_string(&path).map_err(|error| {
        format!("could not read {shown}: {error}; download the hearing model again")
    })?;
    let config = json::parse(&text)?;
    let listed = config
        .get("joint")
        .and_then(|joint| joint.get("vocabulary"))
        .and_then(json::Value::as_array)
        .ok_or_else(|| format!("{shown} lists no words; download the hearing model again"))?;
    listed
        .iter()
        .map(|piece| piece.as_str().map(str::to_string))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("{shown} lists a word that is not text"))
}

fn special(piece: &str) -> bool {
    (piece.starts_with("<|") && piece.ends_with("|>")) || piece == "<unk>" || piece == "<pad>"
}

impl Ear {
    pub fn open(folder: &Path) -> Result<Self, String> {
        let pieces = pieces(folder)?;
        let weights = Weights::open(&folder.join(MODEL_FILE))?;
        let machine = Machine::open()?;
        Ok(Ear {
            encoder: Encoder::load(&machine, &weights)?,
            joint: linear(&machine, &weights, "joint.enc", [JOINED, MODEL])?,
            predictor: Predictor::load(&weights, pieces.len())?,
            machine,
            pieces,
        })
    }

    pub fn tokens(&self, samples: &[f32]) -> Result<Vec<usize>, String> {
        let features = mel::features(samples);
        let encoded = self.encoder.run(&self.machine, &features)?;
        let run = self.machine.run()?;
        let frames = self.joint.same(&run, &encoded, 1)?;
        run.finish()?;
        Ok(self.predictor.tokens(&frames.read()?))
    }

    pub fn hear(&self, samples: &[f32]) -> Result<String, String> {
        let tokens = self.tokens(samples)?;
        let text: String = tokens
            .iter()
            .filter_map(|token| self.pieces.get(*token))
            .filter(|piece| !special(piece))
            .map(|piece| piece.replace(MARK, " "))
            .collect();
        Ok(text.trim().to_string())
    }
}

#[cfg(test)]
mod tests;
