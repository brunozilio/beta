mod block;
mod decoder;
mod generator;
mod norm;
mod prosody;
mod pulse;
mod reader;
mod recurrent;
mod text;

use crate::ops;
use crate::tensor::Machine;
use crate::weights::Weights;
use decoder::{Decoder, Spoken};
use prosody::{Prosody, frames};
use reader::Reader;
use std::collections::HashMap;
use std::path::Path;
use text::Text;

pub const RATE: u32 = 24_000;
const MODEL: &str = "kokoro-v1_0.safetensors";
const HALF_STYLE: usize = 128;

#[derive(Debug, Clone, Copy)]
pub struct Manner {
    pub speed: f32,
    pub noise: Option<u32>,
}

impl Default for Manner {
    fn default() -> Self {
        Manner {
            speed: 1.0,
            noise: Some(1),
        }
    }
}

pub struct Voice {
    machine: Machine,
    letters: HashMap<char, u32>,
    styles: Vec<f32>,
    reader: Reader,
    prosody: Prosody,
    text: Text,
    decoder: Decoder,
}

fn letters(folder: &Path) -> Result<HashMap<char, u32>, String> {
    let path = folder.join("config.json");
    let shown = path.display();
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("could not read {shown}: {error}; download the voice again"))?;
    let config = json::parse(&text)?;
    let vocab = config.get("vocab").and_then(json::Value::as_object);
    let vocab =
        vocab.ok_or_else(|| format!("{shown} lists no sounds; download the voice again"))?;
    let pairs = vocab.iter().filter_map(|(sound, id)| {
        let mut letters = sound.chars();
        let only = letters.next().filter(|_| letters.next().is_none())?;
        Some((only, id.as_f64()? as u32))
    });
    Ok(pairs.collect())
}

impl Voice {
    pub fn open(folder: &Path, name: &str) -> Result<Self, String> {
        let letters = letters(folder)?;
        let weights = Weights::open(&folder.join(MODEL))?;
        let style = Weights::open(&folder.join("voices").join(format!("{name}.safetensors")))?;
        let styles = style.array("voice")?.values;
        let machine = Machine::open()?;
        Ok(Voice {
            letters,
            styles,
            reader: Reader::load(&machine, &weights)?,
            prosody: Prosody::load(&machine, &weights)?,
            text: Text::load(&machine, &weights)?,
            decoder: Decoder::load(&machine, &weights)?,
            machine,
        })
    }

    pub fn longest(&self) -> usize {
        self.reader
            .longest()
            .saturating_sub(2)
            .min(self.styles.len() / (2 * HALF_STYLE))
    }

    fn ids(&self, sounds: &str) -> Vec<u32> {
        let found = sounds
            .chars()
            .filter_map(|sound| self.letters.get(&sound).copied());
        std::iter::once(0).chain(found).chain([0]).collect()
    }

    pub fn say(&self, sounds: &str, manner: Manner) -> Result<Vec<f32>, String> {
        let count = sounds.chars().count();
        let ids = self.ids(sounds);
        if ids.len() <= 2 {
            return Ok(Vec::new());
        }
        if count > self.longest() || manner.speed.is_nan() || manner.speed <= 0.0 {
            return Err(format!(
                "{count} sounds at speed {} cannot be said at once; the most is {}",
                manner.speed,
                self.longest()
            ));
        }
        let style = &self.styles[(count - 1) * 2 * HALF_STYLE..count * 2 * HALF_STYLE];
        let (timbre, rhythm) = style.split_at(HALF_STYLE);
        let run = self.machine.run()?;
        let read = self.reader.run(&run, &ids)?;
        let (prepared, lengths) = self.prosody.timed(&run, &read, rhythm)?;
        let text = self.text.run(&run, &ids)?;
        run.finish()?;
        let frames = frames(&lengths, manner.speed)?;
        let index: Vec<u32> = (0u32..)
            .zip(&frames)
            .flat_map(|(at, count)| std::iter::repeat_n(at, *count as usize))
            .collect();
        let run = self.machine.run()?;
        let rows = index.len();
        let index = self.machine.index(&index)?;
        let prepared = ops::joined(&run, &[(&prepared, &index)], rows)?;
        let text = ops::joined(&run, &[(&text, &index)], rows)?;
        let (pitch, energy) = self.prosody.curves(&run, &prepared, rhythm)?;
        let spoken = Spoken {
            text: &text,
            pitch: &pitch,
            energy: &energy,
            style: timbre,
        };
        let body = self.decoder.body(&run, &spoken)?;
        run.finish()?;
        let pitch = pitch.read()?;
        let run = self.machine.run()?;
        let sound = self
            .decoder
            .sound(&run, &body, timbre, &pitch, manner.noise)?;
        run.finish()?;
        sound.read()
    }
}
