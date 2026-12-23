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
            let file = attempt.args.get("file_path").and_then(Value::as_str);
            match (attempt.tool, file) {
                ("Write", Some("x.md")) => Decision::Deny("writes are refused here".to_string()),
                ("Bash", _)
                    if attempt.args.get("command").and_then(Value::as_str) == Some("touch y") =>
                {
                    Decision::Deny("this command is refused here".to_string())
                }
                _ => Decision::Allow,
            }
        }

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

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("demo-code-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("notes.md"), "one\ntwo\nthree\n").unwrap();
        path
    }

    fn call(code: &str) -> String {
        let (timeout, code) = match code
            .strip_prefix('@')
            .and_then(|rest| rest.split_once('\n'))
        {
            Some((ms, code)) => (ms.parse::<f64>().ok(), code),
            None => (None, code),
        };
        let mut fields = vec![("code".to_string(), Value::String(code.to_string()))];
        fields.extend(timeout.map(|ms| ("timeout".to_string(), Value::Number(ms))));
        let input = Value::Object(fields);
        let line = Value::Object(vec![
            ("call".to_string(), Value::String("REPL".to_string())),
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
            agent: "main",
            files: &machine.files,
            shell: &machine.shell,
            front: &screen,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            vault: &Shelf::default(),
            core: None,
        };
        let mut tools = builtin::tools::all();
        tools.push(Box::new(Code::default()));
        let lent: Vec<&dyn Tool> = tools.iter().map(|tool| tool.as_ref()).collect();
        let job = Job {
            link: Link {
                provider: &Lines,
                credentials: &testkit::Unsigned,
                ctx: &ctx,
                model: None,
                shape: None,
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
        let folder = folder("tools");
        let root = folder.to_string_lossy().into_owned();
        let path = std::env::var("PATH").unwrap_or_default();
        let machine = local::Machine::new(vec![("PATH".to_string(), path.clone())]);
        let found = builtin::tools::code::runnable(&machine.files, &machine.shell, &path, &root);
        assert!(found, "a recent node on PATH should be found");
        let first = "const [read, counted] = await Promise.all([Read({file_path: 'notes.md'}), $`wc -l < ${'notes.md'}`.text()]);\nconst kept = counted.trim();\nlog('read', read.file.content.includes('three'), read.file.numLines);\n({kept, listed: $`ls`.lines()})";
        let second = "const refused = await Write({file_path: 'x.md', content: 'x'}).catch((error) => error.message);\nconst failed = await $`exit 3`.nothrow();\nconst blocked = await $`touch y`.nothrow().then(() => 'ran', (error) => error.stderr);\n[kept, refused, failed.exitCode, typeof require, blocked]";
        let third = "await write('n.txt', 'alpha\\ndemo');\nconst changed = await edit('n.txt', [['alpha', 'one'], ['demo', 'two']]);\nconst found = await searchTools('read file', 3);\n[changed.replacements, await file('n.txt').slice(2), await file('gone.txt').exists(), found.some((tool) => tool.name === 'Read'), (await Glob({pattern: '*.txt'})).filenames.length]";
        let fourth = "const file = 1";
        let (results, past) = played(&root, &[first, second, third, fourth]);
        let (first, second) = (&results[0], &results[1]);
        assert!(!first.1, "{}", first.0);
        assert!(
            first.0.contains("<log>\nread true 4\n</log>"),
            "{}",
            first.0
        );
        assert!(first.0.contains("\"kept\": \"3\""), "{}", first.0);
        assert!(first.0.contains("\"notes.md\""), "{}", first.0);
        assert!(first.0.starts_with("<repl-output>"), "{}", first.0);
        assert!(!second.1, "{}", second.0);
        let expected = "\"3\",\n  \"writes are refused here\",\n  3,\n  \"undefined\",\n  \"this command is refused here\"";
        assert!(second.0.contains(expected), "{}", second.0);
        let fourth = &results[3];
        assert!(
            fourth.1 && fourth.0.contains("the name file is a global of the script"),
            "{}",
            fourth.0
        );
        let third = &results[2];
        assert!(!third.1, "{}", third.0);
        assert!(
            third.0.contains("2,\n  \"two\",\n  false,\n  true"),
            "{}",
            third.0
        );
        let ran = [
            "Read", "Bash", "Bash", "REPL", "Write", "Bash", "Bash", "REPL", "Write", "Read",
            "Edit", "Edit", "Read", "Read", "Glob", "REPL", "REPL",
        ];
        assert_eq!(past, ran);
        assert!(!folder.join("x.md").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn every_shell_command_starts_in_the_root_unless_it_names_a_folder() {
        if !recent_node() {
            return;
        }
        let folder = folder("starts");
        let root = folder.to_string_lossy().into_owned();
        let script = "await $`mkdir -p sub && cd sub && pwd`;\nconst after = (await $`pwd`.text()).trim();\nconst moved = (await $`pwd`.cwd('sub').text()).trim();\n[after.endsWith('/sub'), moved.endsWith('/sub')]";
        let (results, _) = played(&root, &[script]);
        let (text, failed) = &results[0];
        assert!(!failed, "{text}");
        assert!(text.contains("false,\n  true"), "{text}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_syntax_error_names_its_line_and_shows_where() {
        if !recent_node() {
            return;
        }
        let folder = folder("syntax");
        let root = folder.to_string_lossy().into_owned();
        let script = "const a = 1;\nlet b = (;\na";
        let (results, _) = played(&root, &[script]);
        let (text, failed) = &results[0];
        assert!(failed, "{text}");
        assert!(text.contains("SyntaxError"), "{text}");
        assert!(text.contains("(line 2)\nlet b = (;\n"), "{text}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_failed_shell_command_is_named_with_its_exit_and_output() {
        if !recent_node() {
            return;
        }
        let folder = folder("failed");
        let root = folder.to_string_lossy().into_owned();
        let script = "await $`echo oops; exit 4`";
        let (results, _) = played(&root, &[script]);
        let (text, failed) = &results[0];
        assert!(failed, "{text}");
        assert!(
            text.contains("`echo oops; exit 4` failed with exit 4:\noops"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_backslash_in_a_shell_template_reaches_the_shell_as_written() {
        if !recent_node() {
            return;
        }
        let folder = folder("raw");
        let root = folder.to_string_lossy().into_owned();
        let script = "const said = await $`echo a\\(b`.text();\nsaid.trim()";
        let (results, _) = played(&root, &[script]);
        let (text, failed) = &results[0];
        assert!(!failed && text.contains("a(b"), "{text}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_name_declared_without_a_value_starts_undefined_and_lives_on() {
        if !recent_node() {
            return;
        }
        let folder = folder("bare");
        let root = folder.to_string_lossy().into_owned();
        let first = "let caught; try { throw new Error('no') } catch (error) { caught = error.message }\nlet empty, full = 2\nvar kept = 5\n[caught, typeof empty, full]";
        let second = "var kept\nlet empty\n[caught, kept, typeof empty]";
        let (results, _) = played(&root, &[first, second]);
        let (first, second) = (&results[0], &results[1]);
        assert!(!first.1, "{}", first.0);
        assert!(
            first.0.contains("\"no\",\n  \"undefined\",\n  2"),
            "{}",
            first.0
        );
        assert!(!second.1, "{}", second.0);
        assert!(
            second.0.contains("\"no\",\n  5,\n  \"undefined\""),
            "{}",
            second.0
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_script_holds_no_object_of_the_runners_own_realm_and_no_machine_global() {
        if !recent_node() {
            return;
        }
        let folder = folder("realm");
        let root = folder.to_string_lossy().into_owned();
        let script = "const foreign = (value) => value !== null && (typeof value === 'object' || typeof value === 'function') && !(value instanceof Object);\nconst caught = (act) => { try { return act(); } catch (error) { return error; } };\nconst timer = setTimeout(() => {}, 0);\nconst ticking = setInterval(() => {}, 1000);\nclearInterval(ticking);\nconst held = { host: typeof __host === 'undefined' ? null : __host, settle: __host.settle, log: __host.log, search: __host.search, found: __host.search('read', 1), timer, setTimeout, atob, btoa, searched: caught(() => __host.search(1)), described: caught(() => __host.describe({})), decoded: caught(() => atob('%')), encoded: caught(() => btoa('\\u0100')), settling: __host.settle('Nothing', {}) };\nError.prepareStackTrace = (error, sites) => sites;\nconst sites = new Error().stack;\nError.prepareStackTrace = undefined;\nsites.forEach((site, at) => { held['frame ' + at + ' function'] = site.getFunction(); held['frame ' + at + ' this'] = site.getThis(); });\nconst leaked = Object.keys(held).filter((name) => foreign(held[name]));\nconst machine = ['process', 'require', 'module', 'exports', 'fetch', 'Buffer', 'WebSocket', 'XMLHttpRequest', 'navigator', 'global'].filter((name) => typeof globalThis[name] !== 'undefined');\n({leaked, machine, timer: typeof timer, decoded: String(held.decoded), atob: atob(btoa('ok'))})";
        let (results, _) = played(&root, &[script]);
        let (text, failed) = &results[0];
        assert!(!failed, "{text}");
        assert!(text.contains("\"leaked\": []"), "{text}");
        assert!(text.contains("\"machine\": []"), "{text}");
        assert!(text.contains("\"atob\": \"ok\""), "{text}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_slow_script_moves_to_the_background_and_ends_while_the_next_one_runs() {
        if !recent_node() {
            return;
        }
        let folder = folder("background");
        let root = folder.to_string_lossy().into_owned();
        let slow = "@1000\nlog('start');\nawait sleep(1500);\nconst late = await $`echo late`.text();\nlog(late.trim());\n'slow done'";
        let next = "@6000\nawait sleep(2500);\n'waited'";
        let (results, past) = played(&root, &[slow, next]);
        let (moved, later) = (&results[0], &results[1]);
        assert!(
            !moved.1 && moved.0.contains("Script #0 ran past 1000 milliseconds"),
            "{}",
            moved.0
        );
        assert!(!later.1, "{}", later.0);
        assert!(
            later.0.contains("Background script #0 finished:"),
            "{}",
            later.0
        );
        assert!(
            later.0.contains("start\nlate") && later.0.contains("slow done"),
            "{}",
            later.0
        );
        assert!(
            later
                .0
                .ends_with("<result>\nwaited\n</result>\n</repl-output>"),
            "{}",
            later.0
        );
        assert_eq!(past, ["REPL", "Bash", "REPL"]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
