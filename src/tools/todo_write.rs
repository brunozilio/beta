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
                "What needs doing, in the imperative: Run the tests",
            ),
            required(
                "status",
                Schema::Choice(STATUSES),
                "pending, in_progress or completed",
            ),
            required(
                "activeForm",
                Schema::String,
                "The same task while it is done: Running the tests",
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
mod tests {
    use super::*;
    use testkit::{Rig, args};

    const INPUT: &str = r#"{"todos":[{"content":"read","status":"completed","activeForm":"Doing read"},{"content":"edit","status":"in_progress","activeForm":"Doing edit"},{"content":"test","status":"pending","activeForm":"Doing test"}]}"#;

    #[test]
    fn shows_the_tasks_and_returns_them_as_text() {
        let rig = Rig::new();
        let out = TodoWrite.run(&rig.ctx(), &args(INPUT)).unwrap();
        assert_eq!(out, "[x] read\n[~] edit\n[ ] test");
        let shown = rig.front.tasks.lock().unwrap();
        assert_eq!(
            shown[0],
            vec![
                ("read".to_string(), Task::Finished),
                ("edit".to_string(), Task::Running),
                ("test".to_string(), Task::Pending),
            ]
        );
    }

    #[test]
    fn an_unknown_status_lists_the_valid_ones() {
        let rig = Rig::new();
        let err = TodoWrite
            .run(
                &rig.ctx(),
                &args(r#"{"todos":[{"content":"a","status":"done","activeForm":"Doing a"}]}"#),
            )
            .unwrap_err();
        assert!(err.contains("pending, in_progress or completed"));
        assert!(rig.front.tasks.lock().unwrap().is_empty());
    }

    #[test]
    fn missing_todos_say_what_to_pass() {
        let rig = Rig::new();
        let err = TodoWrite.run(&rig.ctx(), &args("{}")).unwrap_err();
        assert!(err.contains("todos is missing"));
    }

    #[test]
    fn an_empty_list_clears_the_tasks() {
        let rig = Rig::new();
        let out = TodoWrite.run(&rig.ctx(), &args(r#"{"todos":[]}"#)).unwrap();
        assert_eq!(out, "Task list is empty");
    }

    #[test]
    fn is_read_only() {
        assert!(TodoWrite.read_only());
    }
}
