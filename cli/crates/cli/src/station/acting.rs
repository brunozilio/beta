use super::desktop::{actions, kind};
use super::{object, text};
use encoding::base64;
use json::Value;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

pub const WIDTH: i64 = 1280;
pub const HEIGHT: i64 = 800;
const MOST: usize = 50;
const LONGEST: f64 = 30.0;
const SETTLE: Duration = Duration::from_millis(400);
const ALIASES: [(&str, &str); 9] = [
    ("enter", "Return"),
    ("return", "Return"),
    ("esc", "Escape"),
    ("escape", "Escape"),
    ("tab", "Tab"),
    ("space", "space"),
    ("cmd", "super"),
    ("backspace", "BackSpace"),
    ("delete", "Delete"),
];

#[derive(Debug, PartialEq)]
pub enum Step {
    Drive(Vec<String>),
    Wait(Duration),
}

fn whole(action: &Value, name: &str) -> Option<i64> {
    let given = action.get(name).and_then(Value::as_f64)?;
    (given.fract() == 0.0).then_some(given as i64)
}

fn place(action: &Value, (x, y): (&str, &str)) -> Result<[String; 3], String> {
    let within = |name: &str, most: i64| {
        let given = whole(action, name).filter(|at| (0..most).contains(at));
        given.ok_or_else(|| format!("{name} must be a whole number from 0 to {}", most - 1))
    };
    let (x, y) = (within(x, WIDTH)?, within(y, HEIGHT)?);
    Ok(["mousemove".to_string(), x.to_string(), y.to_string()])
}

fn counted(action: &Value, name: &str, (usual, most): (i64, i64)) -> Result<String, String> {
    if action.get(name).is_none() {
        return Ok(usual.to_string());
    }
    let given = whole(action, name).filter(|count| (1..=most).contains(count));
    let given = given.ok_or_else(|| format!("{name} must be a whole number from 1 to {most}"))?;
    Ok(given.to_string())
}

fn chord(given: &str) -> Result<String, String> {
    let plain =
        |key: &str| !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let keys: Vec<&str> = given.split('+').map(str::trim).collect();
    if !keys.iter().all(|key| plain(key)) {
        return Err(format!(
            "{given:?} is not a key; name one such as Return, plus or ctrl+s"
        ));
    }
    let named = keys.into_iter().map(|key| {
        let known = ALIASES
            .iter()
            .find(|(name, _)| key.eq_ignore_ascii_case(name));
        known.map_or(key, |(_, real)| real)
    });
    Ok(named.collect::<Vec<_>>().join("+"))
}

fn words(given: &[&str]) -> Vec<String> {
    given.iter().map(|each| each.to_string()).collect()
}

fn click(action: &Value) -> Result<Vec<String>, String> {
    let button = match action.get("button").and_then(Value::as_str) {
        None | Some("left") => "1",
        Some("middle") => "2",
        Some("right") => "3",
        Some(other) => return Err(format!("there is no {other} button")),
    };
    let count = counted(action, "count", (1, 3))?;
    let held = action.get("keys").and_then(Value::as_str);
    let held = held.map(chord).transpose()?;
    let mut line = place(action, ("x", "y"))?.to_vec();
    if let Some(held) = &held {
        line.extend(words(&["keydown", held]));
    }
    line.extend(words(&[
        "click", "--repeat", &count, "--delay", "60", button,
    ]));
    if let Some(held) = &held {
        line.extend(words(&["keyup", held]));
    }
    Ok(line)
}

fn drag(action: &Value) -> Result<Vec<String>, String> {
    let mut line = place(action, ("x", "y"))?.to_vec();
    line.extend(words(&["mousedown", "1", "sleep", "0.1"]));
    line.extend(place(action, ("to_x", "to_y"))?);
    line.extend(words(&["sleep", "0.1", "mouseup", "1"]));
    Ok(line)
}

fn scroll(action: &Value) -> Result<Vec<String>, String> {
    let button = match action.get("direction").and_then(Value::as_str) {
        Some("up") => "4",
        Some("down") => "5",
        Some("left") => "6",
        Some("right") => "7",
        _ => return Err("direction must be up, down, left or right".to_string()),
    };
    let amount = counted(action, "amount", (3, 50))?;
    let mut line = place(action, ("x", "y"))?.to_vec();
    line.extend(words(&[
        "click", "--repeat", &amount, "--delay", "20", button,
    ]));
    Ok(line)
}

fn given<'a>(action: &'a Value, name: &str) -> Result<&'a str, String> {
    let found = action.get(name).and_then(Value::as_str);
    let found = found.filter(|text| !text.is_empty());
    found.ok_or_else(|| format!("{name} is missing"))
}

pub fn step(action: &Value) -> Result<Step, String> {
    Ok(Step::Drive(match kind(action) {
        "click" => click(action)?,
        "move" => place(action, ("x", "y"))?.to_vec(),
        "drag" => drag(action)?,
        "scroll" => scroll(action)?,
        "type" => words(&["type", "--delay", "12", "--", given(action, "text")?]),
        "key" => words(&["key", "--", &chord(given(action, "keys")?)?]),
        "wait" => {
            let seconds = action.get("seconds").and_then(Value::as_f64);
            let seconds = seconds.filter(|each| (0.0..=LONGEST).contains(each));
            let seconds = seconds.ok_or("seconds must be from 0 to 30")?;
            return Ok(Step::Wait(Duration::from_secs_f64(seconds)));
        }
        other => return Err(format!("{other:?} is not an action")),
    }))
}

fn ran(program: &str, arguments: &[String]) -> Result<Vec<u8>, String> {
    let output = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{program} could not start ({error})"))?;
    let told = String::from_utf8_lossy(&output.stderr);
    match output.status.success() && told.trim().is_empty() {
        true => Ok(output.stdout),
        false => Err(told.lines().next().unwrap_or("it failed").to_string()),
    }
}

fn done(step: Step) -> Result<(), String> {
    match step {
        Step::Drive(line) => ran("xdotool", &line).map(|_| thread::sleep(SETTLE)),
        Step::Wait(time) => {
            thread::sleep(time);
            Ok(())
        }
    }
}

fn worked(args: &Value) -> Result<String, String> {
    let all = actions(args);
    if all.len() > MOST {
        return Err(format!("at most {MOST} actions go in one call"));
    }
    let steps: Result<Vec<Step>, String> = all
        .iter()
        .enumerate()
        .map(|(at, each)| step(each).map_err(|why| format!("action {}: {why}", at + 1)))
        .collect();
    for (at, step) in steps?.into_iter().enumerate() {
        done(step).map_err(|why| format!("action {} failed: {why}", at + 1))?;
    }
    Ok(match all.len() {
        0 => "The screen now".to_string(),
        count => format!("{count} done; the screen now"),
    })
}

pub fn act(args: &Value) -> Result<Value, String> {
    let said = worked(args)?;
    let picture = ran("maim", &[])?;
    Ok(object(vec![(
        "content",
        Value::Array(vec![
            object(vec![("type", text("text")), ("text", text(&said))]),
            object(vec![
                ("type", text("image")),
                ("mimeType", text("image/png")),
                ("data", text(&base64::encode(&picture))),
            ]),
        ]),
    )]))
}

#[cfg(test)]
mod tests;
