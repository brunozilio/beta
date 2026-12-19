use super::Place;
use crate::hooks::guardrails::operands::written;

const DEVICES: &str = "/dev/";

pub fn targets(command: &str, place: &Place) -> Vec<String> {
    let named = written(command, true, |_, _| Vec::new());
    let real = named.into_iter().map(|word| place.real(&word));
    real.filter(|path| !path.starts_with(DEVICES)).collect()
}
