use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub line: usize,
    pub units: usize,
}

impl Point {
    pub fn of(value: &Value) -> Option<Point> {
        let number = |key: &str| value.get(key).and_then(Value::as_f64).map(|n| n as usize);
        Some(Point {
            line: number("line")?,
            units: number("character")?,
        })
    }

    pub fn json(self) -> Value {
        Value::Object(vec![
            ("line".into(), Value::Number(self.line as f64)),
            ("character".into(), Value::Number(self.units as f64)),
        ])
    }
}

pub fn units(line: &str, column: usize) -> usize {
    let before = line.chars().take(column.saturating_sub(1));
    before.map(char::len_utf16).sum()
}

pub fn column(line: &str, units: usize) -> usize {
    let mut counted = 0;
    let mut chars = 0;
    for each in line.chars() {
        if counted >= units {
            break;
        }
        counted += each.len_utf16();
        chars += 1;
    }
    chars + 1 + units.saturating_sub(counted)
}

pub fn line_of(text: &str, line: usize) -> Option<&str> {
    text.lines().nth(line)
}

#[cfg(test)]
mod tests;
