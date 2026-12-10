use crate::console::Console;
use builtin::project::settings::{Layer, described};

const CHOICES: [&str; 2] = ["Trust them", "Not now"];
const WARNING: &str = "They run commands and send tokens where they say. Trust them only if you trust this repository; you are asked again whenever they change.";

pub fn ask(console: &dyn Console, layer: &Layer, changed: bool) -> Result<bool, String> {
    let folder = &layer.folder;
    let title = if changed {
        format!("The settings of {folder}/.beta changed")
    } else {
        format!("{folder}/.beta brings settings")
    };
    let mut lines = described(layer);
    lines.extend([String::new(), WARNING.to_string()]);
    let body: Vec<&str> = lines.iter().map(String::as_str).collect();
    Ok(console.choose(&title, &body, &CHOICES)? == Some(0))
}
