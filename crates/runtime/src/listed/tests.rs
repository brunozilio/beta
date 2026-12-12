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
    assert!(
        catalog.contains(
            "- Read(input: {file_path: string, limit?: number, \"-i\"?: boolean}): Reads a file."
        ),
        "{catalog}"
    );
    assert!(!catalog.contains("- Ask("));
    assert_eq!(specs(&[&read, &ask]).len(), 2);
}
