use super::position::{Point, column, line_of, units};
use super::server::Server;
use super::uri::{inside, to_path};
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
    pub symbol: Option<&'a str>,
}

fn named(item: &Value, symbol: &str) -> bool {
    let name = item.get("name").and_then(Value::as_str).unwrap_or("");
    name == symbol
        || name
            .strip_prefix(symbol)
            .is_some_and(|rest| rest.starts_with('('))
}

fn start(range: Option<&Value>) -> Option<Point> {
    Point::of(range?.get("start")?)
}

fn found(items: &[Value], symbol: &str) -> Option<(Option<String>, Point)> {
    for item in items {
        if named(item, symbol) {
            let location = item.get("location");
            let uri = location
                .and_then(|at| at.get("uri"))
                .and_then(Value::as_str);
            let range = item
                .get("selectionRange")
                .or(location.and_then(|at| at.get("range")));
            return Some((
                uri.map(str::to_string),
                start(range).unwrap_or(Point { line: 0, units: 0 }),
            ));
        }
        let children = item
            .get("children")
            .and_then(Value::as_array)
            .unwrap_or_default();
        if let Some(inner) = found(children, symbol) {
            return Some(inner);
        }
    }
    None
}

fn source_line(ctx: &ToolCtx, path: &str, line: usize) -> Option<String> {
    inside(ctx.root, path)?;
    let text = ctx.files.read(path).ok()?;
    line_of(&text, line).map(str::to_string)
}

fn aim(ctx: &ToolCtx, uri: &str, point: Point, symbol: &str) -> Point {
    let Some(line) = to_path(uri).and_then(|path| source_line(ctx, &path, point.line)) else {
        return point;
    };
    let chars: Vec<char> = line.chars().collect();
    let wanted: Vec<char> = symbol.chars().collect();
    let skip = column(&line, point.units) - 1;
    let hit = (skip..chars.len()).find(|at| chars.get(*at..at + wanted.len()) == Some(&wanted[..]));
    match hit {
        Some(at) => Point {
            line: point.line,
            units: units(&line, at + 1),
        },
        None => point,
    }
}

fn on_line(ctx: &ToolCtx, path: &str, wanted: &Wanted, line: usize) -> Result<Point, String> {
    let text = ctx.files.read(path)?;
    let total = text.lines().count();
    let source = line_of(&text, line.saturating_sub(1))
        .filter(|_| line >= 1)
        .ok_or_else(|| format!("line {line} is outside the file; it has {total} lines"))?;
    let column = match (wanted.column, wanted.symbol) {
        (Some(column), _) => column.max(1),
        (None, Some(symbol)) => {
            let byte = source.find(symbol).ok_or_else(|| {
                format!("{symbol} is not on line {line}; give the column or another line")
            })?;
            source.get(..byte).unwrap_or("").chars().count() + 1
        }
        (None, None) => source.chars().take_while(|c| c.is_whitespace()).count() + 1,
    };
    Ok(Point {
        line: line - 1,
        units: units(source, column),
    })
}

pub fn resolve(ctx: &ToolCtx, server: &mut Server, wanted: &Wanted) -> Result<Target, String> {
    match (wanted.path, wanted.line, wanted.symbol) {
        (Some(path), Some(line), _) => {
            let uri = server.sync(ctx, path)?;
            let point = on_line(ctx, path, wanted, line)?;
            Ok(Target { uri, point })
        }
        (Some(path), None, Some(symbol)) => {
            let uri = server.sync(ctx, path)?;
            let params = Value::Object(vec![("textDocument".into(), document(&uri))]);
            let listed = server.ask(ctx, "textDocument/documentSymbol", params)?;
            let shown = inside(ctx.root, path).unwrap_or(path);
            let (_, point) =
                found(listed.as_array().unwrap_or_default(), symbol).ok_or_else(|| {
                    format!(
                        "{shown} has no symbol named {symbol}; list them with the action symbols"
                    )
                })?;
            let point = aim(ctx, &uri, point, symbol);
            Ok(Target { uri, point })
        }
        (None, _, Some(symbol)) => {
            let params = Value::Object(vec![("query".into(), Value::String(symbol.into()))]);
            let listed = server.ask(ctx, "workspace/symbol", params)?;
            let (uri, point) = found(listed.as_array().unwrap_or_default(), symbol)
                .and_then(|(uri, point)| Some((uri?, point)))
                .ok_or_else(|| format!("the workspace has no symbol named {symbol}; check the spelling or give a path"))?;
            if let Some(path) = to_path(&uri)
                .filter(|path| inside(ctx.root, path).is_some() && server.entry.serves(path))
            {
                server.sync(ctx, &path)?;
            }
            let point = aim(ctx, &uri, point, symbol);
            Ok(Target { uri, point })
        }
        _ => Err(
            "give a path with a line (and a column or the symbol on that line), or a symbol name"
                .to_string(),
        ),
    }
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
