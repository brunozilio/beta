#[cfg(test)]
mod tests {
    use builtin::tools::code::Code;
    use json::Value;
    use runtime::{Control, Job, Link, run};
    use sdk::{Attempt, Block, Cache, Config, Decision, Message, Past, Tool, ToolCtx};
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::Mutex;
    use testkit::{Bench, Lines, Screen, Shelf, said};

    #[derive(Default)]
    struct Open {
        past: Vec<String>,
    }

    impl Control for Open {
        fn judge(&mut self, attempt: &Attempt) -> Decision {
            match attempt.tool {
                "write_file" => Decision::Deny("writes are refused here".to_string()),
                _ => Decision::Allow,
            }
        }

        fn always(&mut self, _tool: &str) {}

        fn after(&mut self, past: Past, _text: &str) -> Option<String> {
            self.past.push(past.tool);
            None
        }

        fn stopping(&mut self, _text: &str) -> Option<String> {
            None
        }

        fn turn(&mut self, _made: usize) -> Result<(), String> {
            Ok(())
        }
    }

    fn recent_node() -> bool {
        let checked = Command::new("node")
            .args([
                "-e",
                "process.exit(+process.versions.node.split('.')[0] >= 22 ? 0 : 1)",
            ])
            .status();
        checked.is_ok_and(|status| status.success())
    }

    fn folder() -> PathBuf {
        let path = std::env::temp_dir().join(format!("beta-code-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("notes.md"), "one\ntwo\nthree\n").unwrap();
        path
    }

    fn call(code: &str) -> String {
        let input = Value::Object(vec![("code".to_string(), Value::String(code.to_string()))]);
        let line = Value::Object(vec![
            ("call".to_string(), Value::String("code".to_string())),
            ("input".to_string(), input),
        ]);
        format!("{}\n{{\"done\":true}}\n", line.to_json())
    }

    fn results(messages: &[Message]) -> Vec<(String, bool)> {
        let each = |block: &Block| match block {
            Block::ToolResult {
                content, is_error, ..
            } => Some((content.clone(), *is_error)),
            _ => None,
        };
        messages
            .iter()
            .flat_map(|message| message.blocks.iter())
            .filter_map(each)
            .collect()
    }

    fn played(root: &str, scripts: &[&str]) -> (Vec<(String, bool)>, Vec<String>) {
        let path = std::env::var("PATH").unwrap_or_default();
        let machine = local::Machine::new(vec![("PATH".to_string(), path)]);
        let bench = Bench::default();
        let calls: Vec<String> = scripts.iter().map(|code| call(code)).collect();
        for each in &calls {
            bench.answer(200, &[each]);
        }
        bench.answer(200, &["{\"text\":\"done\"}\n{\"done\":true}\n"]);
        let screen = Screen::default();
        let ctx = bench.ctx();
        let tool_ctx = ToolCtx {
            root,
            files: &machine.files,
            shell: &machine.shell,
            front: &screen,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            vault: &Shelf::default(),
        };
        let mut tools = builtin::tools::all();
        tools.push(Box::new(Code::default()));
        let lent: Vec<&dyn Tool> = tools.iter().map(|tool| tool.as_ref()).collect();
        let job = Job {
            link: Link {
                provider: &Lines,
                ctx: &ctx,
                model: None,
            },
            model: "model-1",
            system: "Help.",
            effort: "medium",
            max_tokens: 1000,
            conversation: "c1",
            cache: Cache::Long,
            tools: &lent,
            ctx: &tool_ctx,
        };
        let (mut messages, mut open) = (vec![said("go")], Open::default());
        let config = Mutex::new(Config::default());
        run(&job, &config, &mut messages, &mut open).unwrap();
        (results(&messages), open.past)
    }

    #[test]
    fn a_script_calls_real_tools_keeps_its_values_and_is_held_to_the_gate() {
        if !recent_node() {
            return;
        }
        let folder = folder();
        let root = folder.to_string_lossy().into_owned();
        let path = std::env::var("PATH").unwrap_or_default();
        let machine = local::Machine::new(vec![("PATH".to_string(), path.clone())]);
        let found = builtin::tools::code::runnable(&machine.files, &machine.shell, &path, &root);
        assert!(found, "a recent node on PATH should be found");
        let first = "const [text, counted] = await Promise.all([read_file({path: 'notes.md'}), $`wc -l < ${'notes.md'}`]);\nkept = counted.trim();\nlog('read', text.includes('three'));\nreturn {kept};";
        let second = "const refused = await write_file({path: 'x.md', content: 'x'}).catch((error) => error.message);\nconst failed = await $`exit 3`.nothrow();\nreturn [kept, refused, failed.status, typeof require];";
        let (results, past) = played(&root, &[first, second]);
        let (first, second) = (&results[0], &results[1]);
        assert!(!first.1, "{}", first.0);
        assert!(first.0.contains("<log>\nread true\n</log>"), "{}", first.0);
        assert!(first.0.contains("\"kept\": \"3\""), "{}", first.0);
        assert!(!second.1, "{}", second.0);
        let expected = "\"3\",\n  \"writes are refused here\",\n  3,\n  \"undefined\"";
        assert!(second.0.contains(expected), "{}", second.0);
        let ran = ["read_file", "bash", "code", "write_file", "bash", "code"];
        assert_eq!(past, ran);
        assert!(!folder.join("x.md").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
