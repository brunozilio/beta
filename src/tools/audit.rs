use crate::ai_providers::support::time;
use json::Value;
use sdk::ToolCtx;

pub const FOLDER: &str = ".beta/audit";
const IGNORE: &str = ".beta/.gitignore";
const WHO: &str = "git config user.email";
const WAIT_MS: u64 = 5_000;

pub struct Gate<'a> {
    pub gate: &'a str,
    pub task: &'a str,
    pub question: &'a str,
    pub answer: &'a [String],
    pub evidence: &'a [(String, String)],
}

pub fn task_id(task: &str) -> Result<&str, String> {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_' | '.');
    if task.is_empty() || task.starts_with('.') || !task.chars().all(plain) {
        return Err(format!(
            "task `{task}` is not a task id; pass the id the tracker gives, such as ABC-123"
        ));
    }
    Ok(task)
}

pub fn evidence(ctx: &ToolCtx, paths: &[String]) -> Result<Vec<(String, String)>, String> {
    paths
        .iter()
        .map(|path| {
            let full = super::args::resolve(ctx.root, path);
            let bytes = ctx.files.read_bytes(&full)?;
            Ok((path.clone(), encoding::sha256::sha256_hex(&bytes)))
        })
        .collect()
}

pub fn record(ctx: &ToolCtx, gate: &Gate) -> Result<String, String> {
    let root = ctx.root.trim_end_matches('/');
    let ignore = format!("{root}/{IGNORE}");
    if !ctx.files.exists(&ignore) {
        ctx.files.write(&ignore, "*\n")?;
    }
    let path = format!("{FOLDER}/{}.jsonl", task_id(gate.task)?);
    let full = format!("{root}/{path}");
    let kept = if ctx.files.exists(&full) {
        ctx.files.read(&full)?
    } else {
        String::new()
    };
    let previous = kept
        .lines()
        .last()
        .map(|line| encoding::sha256::sha256_hex(line.as_bytes()))
        .unwrap_or_default();
    let line = entry(gate, &time::shown(ctx.clock.now_ms()), &who(ctx), &previous);
    ctx.files.append(&full, &format!("{line}\n"))?;
    Ok(path)
}

fn who(ctx: &ToolCtx) -> String {
    match ctx.shell.run(WHO, ctx.root, WAIT_MS) {
        Ok(output) if output.status == 0 && !output.text.trim().is_empty() => {
            output.text.trim().to_string()
        }
        _ => "unknown".to_string(),
    }
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn entry(gate: &Gate, at: &str, by: &str, previous: &str) -> String {
    let evidence = gate.evidence.iter().map(|(path, hash)| {
        Value::Object(vec![
            ("path".to_string(), text(path)),
            ("sha256".to_string(), text(hash)),
        ])
    });
    Value::Object(vec![
        ("at".to_string(), text(at)),
        ("task".to_string(), text(gate.task)),
        ("gate".to_string(), text(gate.gate)),
        ("by".to_string(), text(by)),
        ("question".to_string(), text(gate.question)),
        (
            "answer".to_string(),
            Value::Array(gate.answer.iter().map(|each| text(each)).collect()),
        ),
        ("evidence".to_string(), Value::Array(evidence.collect())),
        ("previous".to_string(), text(previous)),
    ])
    .to_json()
}

#[cfg(test)]
mod tests {
    use super::{Gate, evidence, record, task_id};
    use sdk::ports::{Files, Output};
    use testkit::Rig;

    #[test]
    fn each_gate_is_appended_with_who_when_the_hashes_and_a_link_to_the_line_before() {
        let rig = Rig::new()
            .with_file("/work/specs/changes/ABC-1.md", "spec")
            .shell_says(Ok(Output {
                status: 0,
                text: "ana@corp.test\n".to_string(),
            }))
            .shell_says(Ok(Output {
                status: 1,
                text: String::new(),
            }));
        let ctx = rig.ctx();
        let hashes = evidence(&ctx, &["specs/changes/ABC-1.md".to_string()]).unwrap();
        assert_eq!(hashes[0].1.len(), 64);
        let answer = vec!["Approve".to_string()];
        let gate = Gate {
            gate: "spec",
            task: "ABC-1",
            question: "Approve the spec?",
            answer: &answer,
            evidence: &hashes,
        };
        assert_eq!(record(&ctx, &gate).unwrap(), ".beta/audit/ABC-1.jsonl");
        record(&ctx, &gate).unwrap();
        let kept = rig.files.read("/work/.beta/audit/ABC-1.jsonl").unwrap();
        let lines: Vec<&str> = kept.lines().collect();
        assert!(lines[0].contains(r#""gate":"spec""#), "{}", lines[0]);
        assert!(lines[0].contains(r#""by":"ana@corp.test""#));
        assert!(lines[0].contains(&hashes[0].1));
        assert!(lines[0].contains(r#""previous":"""#));
        assert!(lines[1].contains(r#""by":"unknown""#));
        let linked = encoding::sha256::sha256_hex(lines[0].as_bytes());
        assert!(lines[1].contains(&linked));
        assert_eq!(rig.files.read("/work/.beta/.gitignore").unwrap(), "*\n");
    }

    #[test]
    fn a_task_id_cannot_leave_the_audit_folder() {
        assert!(task_id("ABC-123").is_ok());
        for bad in ["", "../x", "a/b", ".hidden", "a b"] {
            assert!(task_id(bad).is_err(), "{bad}");
        }
    }
}
