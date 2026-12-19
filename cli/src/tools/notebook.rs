use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const KINDS: [&str; 2] = ["code", "markdown"];
const MODES: [&str; 3] = ["replace", "insert", "delete"];

pub struct NotebookEdit;

fn lines(source: &str) -> Value {
    let mut parts = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find('\n') {
        parts.push(Value::String(rest[..=at].to_string()));
        rest = &rest[at + 1..];
    }
    if !rest.is_empty() {
        parts.push(Value::String(rest.to_string()));
    }
    Value::Array(parts)
}

fn id_of(cell: &Value, at: usize) -> String {
    match cell.get("id").and_then(Value::as_str) {
        Some(id) => id.to_string(),
        None => format!("cell-{at}"),
    }
}

fn set(cell: &mut Value, key: &str, value: Value) {
    if let Value::Object(fields) = cell {
        fields.retain(|(name, _)| name != key);
        fields.push((key.to_string(), value));
    }
}

fn fresh(kind: &str, id: String, source: &str) -> Value {
    let mut cell = Value::Object(vec![
        ("cell_type".into(), Value::String(kind.into())),
        ("id".into(), Value::String(id)),
        ("metadata".into(), Value::Object(Vec::new())),
        ("source".into(), lines(source)),
    ]);
    if kind == "code" {
        set(&mut cell, "execution_count", Value::Null);
        set(&mut cell, "outputs", Value::Array(Vec::new()));
    }
    cell
}

fn changed(cells: &mut Vec<Value>, input: &Value, made_id: String) -> Result<String, String> {
    let source = sdk::tool::text(input, "new_source")?;
    let mode = input
        .get("edit_mode")
        .and_then(Value::as_str)
        .unwrap_or("replace");
    let kind = input.get("cell_type").and_then(Value::as_str);
    let wanted = input.get("cell_id").and_then(Value::as_str);
    let found = wanted.map(|id| {
        cells
            .iter()
            .enumerate()
            .position(|(at, cell)| id_of(cell, at) == id)
            .ok_or_else(|| format!("no cell has the id {id}; read the notebook to see the ids"))
    });
    match mode {
        "insert" => {
            let kind =
                kind.ok_or("cell_type is required to insert a cell; pass code or markdown")?;
            let at = match found {
                Some(found) => found? + 1,
                None => 0,
            };
            cells.insert(at, fresh(kind, made_id.clone(), source));
            Ok(format!("Inserted the {kind} cell {made_id}"))
        }
        "delete" => {
            let at = found.ok_or("cell_id is required to delete a cell")??;
            cells.remove(at);
            Ok(format!("Deleted the cell {}", wanted.unwrap_or_default()))
        }
        _ => {
            let at = found.ok_or("cell_id is required to replace a cell")??;
            let cell = &mut cells[at];
            set(cell, "source", lines(source));
            if let Some(kind) = kind {
                set(cell, "cell_type", Value::String(kind.into()));
            }
            if cell.get("cell_type").and_then(Value::as_str) == Some("code") {
                set(cell, "execution_count", Value::Null);
                set(cell, "outputs", Value::Array(Vec::new()));
            }
            Ok(format!(
                "Replaced the source of the cell {}",
                wanted.unwrap_or_default()
            ))
        }
    }
}

impl Tool for NotebookEdit {
    fn name(&self) -> &'static str {
        "NotebookEdit"
    }

    fn description(&self) -> &'static str {
        "Replace, insert or delete one cell of a Jupyter notebook (.ipynb). Read the notebook first to see the cells' ids. edit_mode is replace by default; insert adds a cell after cell_id (at the start without one) and needs cell_type; delete removes the cell. A changed code cell loses its outputs."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "notebook_path",
                Schema::String,
                "The path to the notebook to edit",
            ),
            optional(
                "cell_id",
                Schema::String,
                "The id of the cell to change, or the one to insert after",
            ),
            required("new_source", Schema::String, "The new source of the cell"),
            optional(
                "cell_type",
                Schema::Choice(&KINDS),
                "code or markdown; required to insert",
            ),
            optional(
                "edit_mode",
                Schema::Choice(&MODES),
                "replace (the default), insert or delete",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "notebook_path")
    }

    fn declared(&self, ctx: &ToolCtx, input: &Value) -> Vec<String> {
        super::judged::declared(ctx, &self.paths(input))
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let path = args::landing(ctx, args::filled(input, "notebook_path")?);
        if !path.ends_with(".ipynb") {
            return Err(format!(
                "{path} is not a Jupyter notebook; edit other files with Edit"
            ));
        }
        let mut notebook = json::parse(&ctx.files.read(&path)?).map_err(|error| {
            format!("{path} is not valid JSON ({error}); fix it or rewrite it with Write")
        })?;
        let Some(Value::Array(cells)) = notebook.get("cells").cloned() else {
            return Err(format!("{path} has no cells list"));
        };
        let mut cells = cells;
        let said = changed(&mut cells, input, ctx.random.token(8))?;
        set(&mut notebook, "cells", Value::Array(cells));
        ctx.files
            .write(&path, &format!("{}\n", notebook.to_indented(1)))?;
        Ok(format!("{said} in {path}"))
    }
}

#[cfg(test)]
mod tests;
