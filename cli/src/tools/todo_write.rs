use super::args;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Show, Task, Tool, ToolCtx};

const STATUSES: &[&str] = &["pending", "in_progress", "completed"];

pub struct TodoWrite;

impl Tool for TodoWrite {
    fn name(&self) -> &'static str {
        "TodoWrite"
    }

    fn description(&self) -> &'static str {
        "Replace the task list shown to the person. Send the whole list each time."
    }

    fn schema(&self) -> Schema {
        let todo = Schema::Object(vec![
            required(
                "content",
                Schema::String,
                "What needs doing, in the imperative (Run the tests), in the person's language",
            ),
            required(
                "status",
                Schema::Choice(STATUSES),
                "pending, in_progress or completed",
            ),
            required(
                "activeForm",
                Schema::String,
                "The same task while it is done (Running the tests), in the person's language",
            ),
        ]);
        Schema::Object(vec![required(
            "todos",
            Schema::Array(Box::new(todo)),
            "The complete task list",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let todos = input
            .get("todos")
            .and_then(Value::as_array)
            .ok_or("todos is missing; pass a list of {content, status, activeForm}")?;
        let tasks = todos.iter().map(task).collect::<Result<Vec<_>, _>>()?;
        ctx.front.show(&Show::Tasks(&tasks));
        Ok(render(&tasks))
    }
}

fn task(item: &Value) -> Result<(String, Task), String> {
    let content = args::filled(item, "content")?;
    let status = match args::filled(item, "status")? {
        "pending" => Task::Pending,
        "in_progress" => Task::Running,
        "completed" => Task::Finished,
        other => {
            return Err(format!(
                "status {other:?} is unknown; use pending, in_progress or completed"
            ));
        }
    };
    Ok((content.to_string(), status))
}

fn render(tasks: &[(String, Task)]) -> String {
    if tasks.is_empty() {
        return "Task list is empty".into();
    }
    tasks
        .iter()
        .map(|(content, status)| {
            let mark = match status {
                Task::Pending => "[ ]",
                Task::Running => "[~]",
                Task::Finished => "[x]",
            };
            format!("{mark} {content}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
