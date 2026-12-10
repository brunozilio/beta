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
mod tests {
    use super::parse;

    fn json_of(text: &str) -> String {
        parse(text).unwrap().to_json()
    }

    #[test]
    fn settings_tables_and_comments_are_read() {
        let text = "# top\nmodel = \"mock:demo\" # which model\nlimit = 1_000\nfast = true\n\n[providers.grok]\napi = 'https://x.ai/v1'\n";
        assert_eq!(
            json_of(text),
            r#"{"model":"mock:demo","limit":1000,"fast":true,"providers":{"grok":{"api":"https://x.ai/v1"}}}"#
        );
    }

    #[test]
    fn a_list_of_tables_keeps_each_entry_apart() {
        let text = "[[hooks]]\non = \"stop\"\ncommand = \"make check\"\n\n[[hooks]]\non = \"before_tool\"\ntool = \"bash\"\nagent = \"explore\"\n";
        assert_eq!(
            json_of(text),
            r#"{"hooks":[{"on":"stop","command":"make check"},{"on":"before_tool","tool":"bash","agent":"explore"}]}"#
        );
    }

    #[test]
    fn lists_inline_tables_dotted_names_and_escapes_are_read() {
        let text = "names = [\n  \"a\",\n  \"b\", # last\n]\npoint = { x = 1, y = -2.5 }\na.b = \"say \\\"hi\\\"\\n\"\n\"odd key\" = 'c:\\path'\n";
        assert_eq!(
            json_of(text),
            r#"{"names":["a","b"],"point":{"x":1,"y":-2.5},"a":{"b":"say \"hi\"\n"},"odd key":"c:\\path"}"#
        );
    }

    #[test]
    fn mistakes_name_the_line_and_the_fix() {
        let unquoted = parse("a = 1\nmodel = mock\n").unwrap_err();
        assert!(
            unquoted.starts_with("line 2:") && unquoted.contains("between quotes"),
            "{unquoted}"
        );
        assert!(parse("a = 1\na = 2\n").unwrap_err().contains("set twice"));
        assert!(parse("a = \"open\n").unwrap_err().contains("closing quote"));
        assert!(parse("a = 1 b = 2\n").unwrap_err().contains("own line"));
        assert!(parse("[table\n").is_err());
        assert!(parse("= 3\n").unwrap_err().contains("name is missing"));
        assert!(parse("a = 1\n[a]\nb = 2\n").is_err());
    }

    #[test]
    fn an_empty_file_is_an_empty_table() {
        assert_eq!(json_of("\n# nothing\n"), "{}");
    }
}
