use super::*;
use testkit::{Rig, args};

const NOTEBOOK: &str = r##"{"cells":[{"cell_type":"markdown","id":"intro","metadata":{},"source":["# Title\n"]},{"cell_type":"code","id":"load","metadata":{},"source":["x = 1\n"],"execution_count":3,"outputs":[{"text":"old"}]}],"metadata":{},"nbformat":4,"nbformat_minor":5}"##;

fn edited(input: &str) -> (Result<String, String>, Value) {
    let rig = Rig::new().with_file("/work/a.ipynb", NOTEBOOK);
    let said = NotebookEdit.run(&rig.ctx(), &args(input));
    (said, json::parse(&rig.content("/work/a.ipynb")).unwrap())
}

fn sources(notebook: &Value) -> Vec<String> {
    let cells = notebook
        .get("cells")
        .and_then(Value::as_array)
        .unwrap_or_default();
    cells
        .iter()
        .map(|cell| cell.get("source").map(Value::to_json).unwrap_or_default())
        .collect()
}

#[test]
fn a_code_cell_takes_its_new_source_and_loses_its_outputs() {
    let (said, notebook) =
        edited(r#"{"notebook_path":"a.ipynb","cell_id":"load","new_source":"x = 2\nprint(x)"}"#);
    assert!(
        said.unwrap()
            .starts_with("Replaced the source of the cell load")
    );
    assert_eq!(sources(&notebook)[1], r#"["x = 2\n","print(x)"]"#);
    let cell = &notebook.get("cells").and_then(Value::as_array).unwrap()[1];
    assert_eq!(
        cell.get("outputs").map(Value::to_json).as_deref(),
        Some("[]")
    );
}

#[test]
fn a_cell_is_inserted_after_another_or_deleted() {
    let (said, notebook) = edited(
        r#"{"notebook_path":"a.ipynb","cell_id":"intro","new_source":"y","cell_type":"code","edit_mode":"insert"}"#,
    );
    assert!(said.unwrap().starts_with("Inserted the code cell"));
    assert_eq!(sources(&notebook)[1], r#"["y"]"#);
    let (said, notebook) = edited(
        r#"{"notebook_path":"a.ipynb","cell_id":"intro","new_source":"","edit_mode":"delete"}"#,
    );
    assert!(said.is_ok());
    assert_eq!(sources(&notebook).len(), 1);
}

#[test]
fn a_missing_cell_or_type_and_another_file_say_what_to_pass() {
    let (said, _) = edited(r#"{"notebook_path":"a.ipynb","cell_id":"nope","new_source":"x"}"#);
    assert!(said.unwrap_err().contains("no cell has the id nope"));
    let (said, _) = edited(r#"{"notebook_path":"a.ipynb","new_source":"x","edit_mode":"insert"}"#);
    assert!(said.unwrap_err().contains("cell_type is required"));
    let rig = Rig::new();
    let other = NotebookEdit.run(
        &rig.ctx(),
        &args(r#"{"notebook_path":"a.py","new_source":"x"}"#),
    );
    assert!(other.unwrap_err().contains("not a Jupyter notebook"));
}
