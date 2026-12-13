use super::position::{Point, line_of, units};
use super::server::Server;
use json::Value;
use sdk::ToolCtx;

pub struct Target {
    pub uri: String,
    pub point: Point,
}

pub struct Wanted<'a> {
    pub path: Option<&'a str>,
    pub line: Option<usize>,
    pub column: Option<usize>,
}

fn on_line(ctx: &ToolCtx, path: &str, wanted: &Wanted, line: usize) -> Result<Point, String> {
    let text = ctx.files.read(path)?;
    let total = text.lines().count();
    let source = line_of(&text, line.saturating_sub(1))
        .filter(|_| line >= 1)
        .ok_or_else(|| format!("line {line} is outside the file; it has {total} lines"))?;
    let column = match wanted.column {
        Some(column) => column.max(1),
        None => source.chars().take_while(|c| c.is_whitespace()).count() + 1,
    };
    Ok(Point {
        line: line - 1,
        units: units(source, column),
    })
}

pub fn resolve(ctx: &ToolCtx, server: &mut Server, wanted: &Wanted) -> Result<Target, String> {
    let (Some(path), Some(line)) = (wanted.path, wanted.line) else {
        return Err("give filePath, line and character, counted from 1".to_string());
    };
    let uri = server.sync(ctx, path)?;
    let point = on_line(ctx, path, wanted, line)?;
    Ok(Target { uri, point })
}

pub fn document(uri: &str) -> Value {
    Value::Object(vec![("uri".into(), Value::String(uri.into()))])
}

pub fn at(target: &Target) -> Vec<(String, Value)> {
    vec![
        ("textDocument".into(), document(&target.uri)),
        ("position".into(), target.point.json()),
    ]
}
