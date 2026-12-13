mod reader;
mod table;

use json::Value;
use reader::Reader;
use table::{Step, set, walk};

pub fn parse(text: &str) -> Result<Value, String> {
    let mut reader = Reader::new(text);
    let mut root = Value::Object(Vec::new());
    let mut table: Vec<Step> = Vec::new();
    loop {
        reader.skip(true);
        let Some(next) = reader.peek() else {
            return Ok(root);
        };
        let parsed = if next == '[' {
            header(&mut reader, &mut root).map(|path| table = path)
        } else {
            pair(&mut reader, &mut root, &table)
        };
        parsed.map_err(|error| format!("line {}: {error}", reader.line()))?;
    }
}

fn header(reader: &mut Reader, root: &mut Value) -> Result<Vec<Step>, String> {
    reader.expect('[')?;
    let many = reader.eat('[');
    let key = reader.key()?;
    reader.expect(']')?;
    if many {
        reader.expect(']')?;
    }
    reader.end_of_line()?;
    let mut path: Vec<Step> = key.iter().cloned().map(Step::Key).collect();
    if !many {
        walk(root, &path)?;
        return Ok(path);
    }
    let Some((last, parents)) = key.split_last() else {
        return Err("a name is missing".to_string());
    };
    let parents: Vec<Step> = parents.iter().cloned().map(Step::Key).collect();
    let Value::Object(fields) = walk(root, &parents)? else {
        return Err(format!(
            "`{last}` is declared inside something that is not a table"
        ));
    };
    match fields.iter_mut().find(|(name, _)| name == last) {
        Some((_, Value::Array(items))) => items.push(Value::Object(Vec::new())),
        Some(_) => return Err(format!("`{last}` is both a setting and a list of tables")),
        None => fields.push((last.clone(), Value::Array(vec![Value::Object(Vec::new())]))),
    }
    path.push(Step::Last);
    Ok(path)
}

fn pair(reader: &mut Reader, root: &mut Value, table: &[Step]) -> Result<(), String> {
    let key = reader.key()?;
    reader.skip(false);
    reader.expect('=')?;
    let value = reader.value()?;
    reader.end_of_line()?;
    set(walk(root, table)?, &key, value)
}

#[cfg(test)]
mod tests;
