#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Super,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub held: Vec<Modifier>,
    pub key: String,
}

pub(crate) fn modifier(name: &str) -> Option<Modifier> {
    Some(match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Modifier::Ctrl,
        "shift" => Modifier::Shift,
        "alt" | "option" | "opt" => Modifier::Alt,
        "super" | "cmd" | "command" | "meta" | "win" => Modifier::Super,
        _ => return None,
    })
}

pub fn modifiers(text: &str) -> Result<Vec<Modifier>, String> {
    let named = text
        .split('+')
        .map(str::trim)
        .filter(|each| !each.is_empty());
    named
        .map(|name| modifier(name).ok_or_else(|| format!("{name:?} is not a modifier key")))
        .collect()
}

pub fn chord(text: &str) -> Result<Chord, String> {
    let empty = || "name a key, such as \"Return\" or \"ctrl+s\"".to_string();
    let (held, key) = match text.strip_suffix("++") {
        Some(held) => (held, "+"),
        None => match text.rsplit_once('+') {
            Some((held, key)) if !key.is_empty() => (held, key),
            _ => ("", text),
        },
    };
    let key = if key == " " { key } else { key.trim() };
    if key.is_empty() {
        return Err(empty());
    }
    Ok(Chord {
        held: modifiers(held)?,
        key: key.to_string(),
    })
}

impl Chord {
    pub fn system(&self) -> bool {
        let has = |wanted| self.held.contains(&wanted);
        let key = match self.key.to_ascii_lowercase().as_str() {
            " " => "space".to_string(),
            "esc" => "escape".to_string(),
            other => other.to_string(),
        };
        let leaves = matches!(key.as_str(), "q" | "tab" | "space" | "h" | "m" | "`" | "l");
        let forces = has(Modifier::Alt) && key == "escape";
        let alone = modifier(&key) == Some(Modifier::Super);
        if alone || has(Modifier::Super) && (leaves || forces) {
            return true;
        }
        if has(Modifier::Alt) && matches!(key.as_str(), "tab" | "f4" | "f2") {
            return true;
        }
        let ends = matches!(key.as_str(), "delete" | "backspace" | "escape");
        let switches = key.starts_with('f') && key.len() > 1;
        has(Modifier::Ctrl) && has(Modifier::Alt) && (ends || switches)
    }
}

#[cfg(test)]
mod tests;
