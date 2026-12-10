const FENCE: &str = "---";
const SHAPE: &str = "it must start with a `---` line, then `name:` and `description:` lines, a closing `---` line and the instructions";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Document {
    fields: Vec<(String, String)>,
    pub body: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Plain,
    Folded,
    Literal,
}

impl Document {
    pub fn text(&self, key: &str) -> Option<&str> {
        let found = self.fields.iter().rev().find(|(name, _)| name == key);
        found
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    pub fn list(&self, key: &str) -> Option<Vec<String>> {
        let value = self.text(key)?;
        let inner = value.trim_start_matches('[').trim_end_matches(']');
        let words = inner.split([',', ' ']).map(|word| unquoted(word.trim()));
        Some(words.filter(|word| !word.is_empty()).collect())
    }

    pub fn flag(&self, key: &str) -> bool {
        matches!(self.text(key), Some("true" | "yes"))
    }
}

pub fn parse(text: &str) -> Result<Document, String> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some(FENCE) {
        return Err(SHAPE.to_string());
    }
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut block = Block::Plain;
    for line in lines.by_ref() {
        if line.trim_end() == FENCE {
            let body = lines.collect::<Vec<_>>().join("\n");
            return Ok(Document {
                fields,
                body: body.trim().to_string(),
            });
        }
        block = read(line, block, &mut fields)?;
    }
    Err(SHAPE.to_string())
}

fn read(line: &str, block: Block, fields: &mut Vec<(String, String)>) -> Result<Block, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return Ok(block);
    }
    let nested = line.starts_with([' ', '\t']);
    if let Some(item) = trimmed
        .strip_prefix("- ")
        .or((trimmed == "-").then_some(""))
    {
        if let Some((_, value)) = fields.last_mut() {
            joined(value, &unquoted(item), ", ");
        }
        return Ok(block);
    }
    if nested && block != Block::Plain {
        if let Some((_, value)) = fields.last_mut() {
            joined(
                value,
                trimmed,
                if block == Block::Literal { "\n" } else { " " },
            );
        }
        return Ok(block);
    }
    if nested {
        return Ok(block);
    }
    let Some((key, value)) = trimmed.split_once(':') else {
        return Err(format!("the line `{trimmed}` is not `key: value`"));
    };
    let value = value.trim();
    let block = match value.chars().next() {
        Some('>') => Block::Folded,
        Some('|') => Block::Literal,
        _ => Block::Plain,
    };
    let kept = if block == Block::Plain {
        unquoted(value)
    } else {
        String::new()
    };
    fields.push((key.trim().to_string(), kept));
    Ok(block)
}

fn joined(value: &mut String, more: &str, between: &str) {
    if !value.is_empty() {
        value.push_str(between);
    }
    value.push_str(more);
}

fn unquoted(value: &str) -> String {
    let quoted = |mark: char| value.len() >= 2 && value.starts_with(mark) && value.ends_with(mark);
    if quoted('"')
        && let Ok(json::Value::String(text)) = json::parse(value)
    {
        return text;
    }
    if quoted('\'') {
        return value[1..value.len() - 1].replace("''", "'");
    }
    value.to_string()
}

pub fn write(fields: &[(&str, String)], body: &str) -> String {
    let mut lines = vec![FENCE.to_string()];
    for (key, value) in fields {
        let quoted = json::Value::String(value.clone()).to_json();
        lines.push(format!("{key}: {quoted}"));
    }
    lines.push(FENCE.to_string());
    format!("{}\n\n{}\n", lines.join("\n"), body.trim())
}

#[cfg(test)]
mod tests {
    use super::{parse, write};

    #[test]
    fn the_fields_and_the_instructions_are_read_from_the_file() {
        let text = "---\nname: spec\ndescription: \"Write the spec: \\\"carefully\\\"\"\ntools: [read_file, grep]\nread_only: true\n---\n\n# Steps\n\n1. Read.\n";
        let document = parse(text).unwrap();
        assert_eq!(document.text("name"), Some("spec"));
        assert_eq!(
            document.text("description"),
            Some("Write the spec: \"carefully\"")
        );
        assert_eq!(
            document.list("tools"),
            Some(vec!["read_file".to_string(), "grep".to_string()])
        );
        assert!(document.flag("read_only"));
        assert!(!document.flag("missing"));
        assert_eq!(document.body, "# Steps\n\n1. Read.");
    }

    #[test]
    fn lists_folded_text_and_nested_maps_are_read_as_yaml_writes_them() {
        let text = "---\r\nname: 'it''s'\r\ndescription: >\r\n  one\r\n  two\r\ntools:\r\n  - read_file\r\n  - \"grep\"\r\nmetadata:\r\n  name: other\r\n# a note\r\n---\r\nbody";
        let document = parse(text).unwrap();
        assert_eq!(document.text("name"), Some("it's"));
        assert_eq!(document.text("description"), Some("one two"));
        assert_eq!(
            document.list("tools"),
            Some(vec!["read_file".to_string(), "grep".to_string()])
        );
        assert_eq!(document.text("metadata"), None);
        assert_eq!(document.body, "body");
    }

    #[test]
    fn a_file_without_its_fences_or_with_a_bad_line_says_what_shape_it_needs() {
        assert!(parse("name: spec\n").unwrap_err().contains("`---`"));
        assert!(parse("---\nname: spec\n").unwrap_err().contains("closing"));
        assert!(
            parse("---\njust words\n---\n")
                .unwrap_err()
                .contains("`just words`")
        );
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        let fields = [
            ("name", "spec".to_string()),
            ("description", "Say \"why\": then stop".to_string()),
        ];
        let text = write(&fields, "\n1. Read.\n");
        let document = parse(&text).unwrap();
        assert_eq!(document.text("name"), Some("spec"));
        assert_eq!(document.text("description"), Some("Say \"why\": then stop"));
        assert_eq!(document.body, "1. Read.");
    }
}
