use super::Op;
use ui::safe;
use ui::theme::TodoLine;

fn output(raw: &str) -> String {
    safe::text(&toolbox::ansi::strip(raw))
}

impl Op {
    pub fn safe(&self) -> Op {
        match self {
            Op::Welcome(lines) => {
                Op::Welcome(lines.iter().map(|line| safe::styled(line)).collect())
            }
            Op::Print(text) => Op::Print(safe::styled(text)),
            Op::Notice(text) => Op::Notice(safe::styled(text)),
            Op::Echo(text) => Op::Echo(safe::text(text)),
            Op::Stream(text, thinking) => Op::Stream(safe::text(text), *thinking),
            Op::Call {
                name,
                args,
                preview,
            } => Op::Call {
                name: safe::text(name),
                args: safe::value(args),
                preview: preview.as_deref().map(safe::text),
            },
            Op::Result {
                name,
                ok,
                text,
                diff,
            } => Op::Result {
                name: safe::text(name),
                ok: *ok,
                text: output(text),
                diff: diff.as_deref().map(safe::text),
            },
            Op::Tasks(tasks) => Op::Tasks(tasks.iter().map(task).collect()),
            agent => agent.safe_agent(),
        }
    }

    fn safe_agent(&self) -> Op {
        match self {
            Op::AgentStart {
                id,
                agent,
                label,
                prompt,
            } => Op::AgentStart {
                id: id.clone(),
                agent: safe::text(agent),
                label: safe::text(label),
                prompt: safe::value(prompt),
            },
            Op::AgentStep { id, step, tokens } => Op::AgentStep {
                id: id.clone(),
                step: safe::text(step),
                tokens: *tokens,
            },
            Op::AgentText { id, text } => Op::AgentText {
                id: id.clone(),
                text: safe::text(text),
            },
            Op::AgentResult { id, ok, text } => Op::AgentResult {
                id: id.clone(),
                ok: *ok,
                text: output(text),
            },
            Op::AgentDone { id, ok, text, end } => Op::AgentDone {
                id: id.clone(),
                ok: *ok,
                text: safe::text(text),
                end: *end,
            },
            other => other.clone(),
        }
    }
}

fn task(task: &TodoLine) -> TodoLine {
    TodoLine {
        content: safe::text(&task.content),
        status: task.status,
    }
}
