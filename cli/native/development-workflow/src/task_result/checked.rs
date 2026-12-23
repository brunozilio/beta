use json::Value;
use toolbox::pieces::{CAPTION, CODE, DOCUMENT, FILES, LONGEST, MADE, NAME, VIDEO, ending};

#[derive(Debug, PartialEq)]
pub struct Piece {
    pub path: String,
    pub name: String,
}

#[derive(Debug, PartialEq)]
pub struct Given {
    pub kind: String,
    pub files: Vec<Piece>,
}

fn line(value: &Value, name: &str) -> Result<String, String> {
    let given = match value.get(name) {
        None | Some(Value::Null) => "",
        Some(given) => given.as_str().ok_or(format!("{name} must be text"))?,
    };
    if given.chars().any(char::is_control) {
        return Err(format!("{name} must be one line"));
    }
    Ok(given.trim().to_string())
}

fn lasts(path: &str, value: &Value) -> Result<(), String> {
    let seconds = value.get("seconds").and_then(Value::as_f64).unwrap_or(0.0);
    let scene = ending(path) == Some("svg");
    match !scene || (1.0..=LONGEST as f64).contains(&seconds) {
        true => Ok(()),
        false => Err(format!(
            "say how many seconds {path} lasts, from 1 to {LONGEST}"
        )),
    }
}

fn piece(kind: &str, value: &Value) -> Result<Piece, String> {
    let path = line(value, "path")?;
    if path.is_empty() || path.split('/').any(|part| matches!(part, "." | "..")) {
        return Err(format!(
            "\"{path}\" must be a plain path inside the results folder"
        ));
    }
    let name = line(value, "name")?;
    if name.chars().count() > NAME {
        return Err(format!("the name of {path} is over {NAME} characters"));
    }
    if kind == VIDEO {
        lasts(&path, value)?;
    }
    Ok(Piece { path, name })
}

pub fn checked(input: &Value) -> Result<Given, String> {
    let kind = line(input, "kind")?;
    if kind != CODE && !MADE.contains(&kind.as_str()) {
        return Err("give kind as image, video, document or code".to_string());
    }
    let files = input.get("files").and_then(Value::as_array).unwrap_or(&[]);
    if files.len() > FILES {
        return Err(format!("give {FILES} files at most"));
    }
    if kind == CODE && !files.is_empty() {
        return Err(
            "a change in the code is delivered by its commits; leave files out".to_string(),
        );
    }
    if kind == DOCUMENT && files.len() > 1 {
        return Err("give a document as one file; the board lays out its pages".to_string());
    }
    let caption = input.get("caption").and_then(Value::as_str).unwrap_or("");
    if caption.chars().count() > CAPTION {
        return Err(format!("the caption is over {CAPTION} characters"));
    }
    let files: Result<Vec<Piece>, String> = files.iter().map(|file| piece(&kind, file)).collect();
    Ok(Given {
        files: files?,
        kind,
    })
}
