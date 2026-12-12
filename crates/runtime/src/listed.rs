use json::Value;
use sdk::{Tool, ToolSpec};

const CATALOG: &str = "Your other tools are functions inside a script, not tools of your own; describeTool(name) gives one's full description and arguments:";

fn typed(schema: &Value) -> String {
    if let Some(options) = schema.get("enum").and_then(Value::as_array) {
        let quoted: Vec<String> = options.iter().map(Value::to_json).collect();
        return quoted.join(" | ");
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("array") => format!("{}[]", schema.get("items").map_or("unknown".into(), typed)),
        Some("integer" | "number") => "number".into(),
        Some("object") | None if schema.get("properties").is_some() => fields(schema),
        Some(other) => other.into(),
        None => "unknown".into(),
    }
}

fn fields(schema: &Value) -> String {
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let properties = schema
        .get("properties")
        .and_then(Value::as_object)
        .unwrap_or_default();
    let shown: Vec<String> = properties
        .iter()
        .map(|(name, value)| {
            let plain = name.chars().all(|c| c.is_alphanumeric() || c == '_');
            let key = match plain {
                true => name.clone(),
                false => Value::String(name.clone()).to_json(),
            };
            let mark = if required.contains(&name.as_str()) {
                ""
            } else {
                "?"
            };
            format!("{key}{mark}: {}", typed(value))
        })
        .collect();
    format!("{{{}}}", shown.join(", "))
}

fn first_sentence(text: &str) -> &str {
    let end = text.find(". ").map_or(text.len(), |at| at + 1);
    text[..end].trim()
}

fn catalog(tools: &[&dyn Tool]) -> String {
    let lines = tools.iter().map(|tool| {
        let input = typed(&tool.schema().to_json());
        format!(
            "- {}(input: {input}): {}",
            tool.name(),
            first_sentence(tool.description())
        )
    });
    std::iter::once(CATALOG.to_string())
        .chain(lines)
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn specs(tools: &[&dyn Tool]) -> Vec<ToolSpec> {
    let absorbed = |tool: &&dyn Tool| {
        tools
            .iter()
            .any(|other| other.name() != tool.name() && other.absorbs(tool.name()))
    };
    tools
        .iter()
        .filter(|tool| !absorbed(tool))
        .map(|tool| {
            let inside: Vec<&dyn Tool> = tools
                .iter()
                .copied()
                .filter(|other| other.name() != tool.name() && tool.absorbs(other.name()))
                .collect();
            let description = match inside.is_empty() {
                true => tool.description().to_string(),
                false => format!("{}\n\n{}", tool.description(), catalog(&inside)),
            };
            ToolSpec {
                name: tool.name().to_string(),
                description,
                schema: tool.schema().to_json(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{specs, typed};
    use json::Value;
    use json::schema::{Schema, optional, required};
    use sdk::{Tool, ToolCtx};

    struct Named(&'static str, bool);

    impl Tool for Named {
        fn name(&self) -> &'static str {
            self.0
        }

        fn description(&self) -> &'static str {
            "Reads a file. More words here."
        }

        fn schema(&self) -> Schema {
            Schema::Object(vec![
                required("file_path", Schema::String, "Path"),
                optional("limit", Schema::Integer, "Lines"),
                optional("-i", Schema::Boolean, "Case"),
            ])
        }

        fn read_only(&self) -> bool {
            true
        }

        fn absorbs(&self, name: &str) -> bool {
            self.1 && name != "Ask"
        }

        fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
            Ok(String::new())
        }
    }

    #[test]
    fn a_schema_reads_as_a_typescript_type() {
        let schema = Named("Read", false).schema().to_json();
        assert_eq!(
            typed(&schema),
            r#"{file_path: string, limit?: number, "-i"?: boolean}"#
        );
    }

    #[test]
    fn a_tool_that_absorbs_others_lists_them_and_they_leave_the_list() {
        let (read, ask, script) = (
            Named("Read", false),
            Named("Ask", false),
            Named("REPL", true),
        );
        let listed = specs(&[&read, &ask, &script]);
        let names: Vec<&str> = listed.iter().map(|spec| spec.name.as_str()).collect();
        assert_eq!(names, ["Ask", "REPL"]);
        let catalog = &listed[1].description;
        assert!(catalog.contains("- Read(input: {file_path: string, limit?: number, \"-i\"?: boolean}): Reads a file."), "{catalog}");
        assert!(!catalog.contains("- Ask("));
        assert_eq!(specs(&[&read, &ask]).len(), 2);
    }
}
