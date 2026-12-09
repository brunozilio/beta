use json::Value;

pub fn parse(text: &str) -> Result<Value, String> {
    let mut reader = Reader {
        letters: text.chars().collect(),
        at: 0,
    };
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

#[derive(Clone)]
enum Step {
    Key(String),
    Last,
}

struct Reader {
    letters: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.letters.get(self.at).copied()
    }

    fn take(&mut self) -> Option<char> {
        let letter = self.peek();
        self.at += 1;
        letter
    }

    fn eat(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.at += 1;
        }
        found
    }

    fn expect(&mut self, wanted: char) -> Result<(), String> {
        if self.eat(wanted) {
            Ok(())
        } else {
            Err(format!("expected `{wanted}`"))
        }
    }

    fn line(&self) -> usize {
        let seen = self.letters.iter().take(self.at.min(self.letters.len()));
        1 + seen.filter(|letter| **letter == '\n').count()
    }

    fn skip(&mut self, lines: bool) {
        while let Some(letter) = self.peek() {
            match letter {
                ' ' | '\t' | '\r' => self.at += 1,
                '\n' if lines => self.at += 1,
                '#' => {
                    while self.peek().is_some_and(|letter| letter != '\n') {
                        self.at += 1;
                    }
                }
                _ => return,
            }
        }
    }

    fn end_of_line(&mut self) -> Result<(), String> {
        self.skip(false);
        match self.peek() {
            None | Some('\n') => Ok(()),
            Some(letter) => Err(format!(
                "unexpected `{letter}`; put each setting on its own line"
            )),
        }
    }

    fn word(&mut self) -> String {
        let bare = |letter: char| letter.is_ascii_alphanumeric() || "-_.+:".contains(letter);
        let mut word = String::new();
        while let Some(letter) = self.peek().filter(|letter| bare(*letter)) {
            word.push(letter);
            self.at += 1;
        }
        word
    }

    fn quoted(&mut self, quote: char) -> Result<String, String> {
        let mut text = String::new();
        loop {
            match self.take() {
                None | Some('\n') => {
                    return Err("a text value is missing its closing quote".to_string());
                }
                Some(letter) if letter == quote => return Ok(text),
                Some('\\') if quote == '"' => text.push(self.escape()?),
                Some(letter) => text.push(letter),
            }
        }
    }

    fn escape(&mut self) -> Result<char, String> {
        match self.take() {
            Some('n') => Ok('\n'),
            Some('t') => Ok('\t'),
            Some('r') => Ok('\r'),
            Some('"') => Ok('"'),
            Some('\\') => Ok('\\'),
            other => Err(format!(
                "unknown escape `\\{}`; use \\n, \\t, \\\" or \\\\",
                other.unwrap_or(' ')
            )),
        }
    }

    fn key(&mut self) -> Result<Vec<String>, String> {
        let mut parts = Vec::new();
        loop {
            self.skip(false);
            let part = match self.peek() {
                Some(quote @ ('"' | '\'')) => {
                    self.at += 1;
                    self.quoted(quote)?
                }
                _ => {
                    let bare = |letter: char| {
                        letter.is_ascii_alphanumeric() || letter == '-' || letter == '_'
                    };
                    let mut word = String::new();
                    while let Some(letter) = self.peek().filter(|letter| bare(*letter)) {
                        word.push(letter);
                        self.at += 1;
                    }
                    word
                }
            };
            if part.is_empty() {
                return Err("a name is missing".to_string());
            }
            parts.push(part);
            self.skip(false);
            if !self.eat('.') {
                return Ok(parts);
            }
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        self.skip(false);
        match self.peek() {
            Some(quote @ ('"' | '\'')) => {
                self.at += 1;
                self.quoted(quote).map(Value::String)
            }
            Some('[') => self.list(),
            Some('{') => self.inline(),
            _ => plain(&self.word()),
        }
    }

    fn list(&mut self) -> Result<Value, String> {
        self.expect('[')?;
        let mut items = Vec::new();
        loop {
            self.skip(true);
            if self.eat(']') {
                return Ok(Value::Array(items));
            }
            items.push(self.value()?);
            self.skip(true);
            if !self.eat(',') {
                self.skip(true);
                self.expect(']')?;
                return Ok(Value::Array(items));
            }
        }
    }

    fn inline(&mut self) -> Result<Value, String> {
        self.expect('{')?;
        let mut table = Value::Object(Vec::new());
        loop {
            self.skip(false);
            if self.eat('}') {
                return Ok(table);
            }
            let key = self.key()?;
            self.expect('=')?;
            let value = self.value()?;
            set(&mut table, &key, value)?;
            self.skip(false);
            if !self.eat(',') {
                self.expect('}')?;
                return Ok(table);
            }
        }
    }
}

fn plain(word: &str) -> Result<Value, String> {
    match word {
        "true" => Ok(Value::Bool(true)),
        "false" => Ok(Value::Bool(false)),
        "" => Err("a value is missing after `=`".to_string()),
        _ => {
            let number = word.replace('_', "").parse::<f64>();
            number
                .map(Value::Number)
                .map_err(|_| format!("`{word}` is not a value; put text between quotes"))
        }
    }
}

fn child<'a>(table: &'a mut Value, key: &str) -> Result<&'a mut Value, String> {
    let Value::Object(fields) = table else {
        return Err(format!(
            "`{key}` is set inside something that is not a table"
        ));
    };
    let at = match fields.iter().position(|(name, _)| name == key) {
        Some(at) => at,
        None => {
            fields.push((key.to_string(), Value::Object(Vec::new())));
            fields.len() - 1
        }
    };
    fields
        .get_mut(at)
        .map(|(_, value)| value)
        .ok_or_else(|| key.to_string())
}

fn walk<'a>(root: &'a mut Value, path: &[Step]) -> Result<&'a mut Value, String> {
    let mut here = root;
    for step in path {
        here = match step {
            Step::Key(key) => child(here, key)?,
            Step::Last => match here {
                Value::Array(items) => items.last_mut().ok_or("an empty list of tables")?,
                _ => return Err("a `[[name]]` table shares its name with a setting".to_string()),
            },
        };
    }
    Ok(here)
}

fn set(table: &mut Value, key: &[String], value: Value) -> Result<(), String> {
    let Some((last, parents)) = key.split_last() else {
        return Err("a name is missing".to_string());
    };
    let mut here = table;
    for parent in parents {
        here = child(here, parent)?;
    }
    let Value::Object(fields) = here else {
        return Err(format!(
            "`{last}` is set inside something that is not a table"
        ));
    };
    if fields.iter().any(|(name, _)| name == last) {
        return Err(format!("`{last}` is set twice"));
    }
    fields.push((last.clone(), value));
    Ok(())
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
        let text = "# top\nmodel = \"mock:demo\" # which model\nlimit = 1_000\nfast = true\n\n[providers.grok-subscription]\napi = 'https://x.ai/v1'\n";
        assert_eq!(
            json_of(text),
            r#"{"model":"mock:demo","limit":1000,"fast":true,"providers":{"grok-subscription":{"api":"https://x.ai/v1"}}}"#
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
