use crate::call::{Call, Ready, block};
use crate::run::{Control, Job};
use sdk::{Block, Output};
use std::thread;

const STOPPED: &str = "the tool stopped unexpectedly; try the call again on its own";

pub(crate) fn results(job: &Job, calls: &[Call], control: &mut dyn Control) -> Vec<Block> {
    let attempted = outcomes(job, calls, control, false);
    let paired = calls.iter().zip(attempted);
    paired
        .map(|(call, attempted)| block(call, attempted))
        .collect()
}

pub(crate) fn outcomes(
    job: &Job,
    calls: &[Call],
    control: &mut dyn Control,
    whole: bool,
) -> Vec<Result<Output, String>> {
    let together = calls.len() > 1 && calls.iter().all(|call| job.concurrent(call));
    if !together {
        let each = calls.iter();
        return each.map(|call| job.attempt(call, control, whole)).collect();
    }
    let ready: Vec<Result<Ready, String>> = calls
        .iter()
        .map(|call| job.ready(call, control, whole))
        .collect();
    let ran = run_together(job, calls, &ready);
    let finished = calls.iter().zip(ready).zip(ran);
    finished
        .map(|((call, ready), outcome)| {
            ready.and_then(|ready| job.finish(call, &ready, outcome, control))
        })
        .collect()
}

fn run_together(
    job: &Job,
    calls: &[Call],
    ready: &[Result<Ready, String>],
) -> Vec<Result<Output, String>> {
    thread::scope(|scope| {
        let started: Vec<_> = calls
            .iter()
            .zip(ready)
            .map(|(call, ready)| {
                let ready = ready.as_ref().ok()?;
                Some(scope.spawn(move || ready.run(job, call)))
            })
            .collect();
        started
            .into_iter()
            .map(|handle| match handle {
                Some(handle) => handle.join().unwrap_or_else(|_| Err(STOPPED.to_string())),
                None => Err(String::new()),
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use crate::ask::Link;
    use crate::run::{Control, Job, run};
    use json::Value;
    use json::schema::Schema;
    use sdk::{
        Attempt, Block, Cache, Calls, Config, Decision, Message, Output, Past, Tool, ToolCtx,
    };
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};
    use testkit::{Bench, Lines, Memory, Screen, Shelf, said};

    const PATIENCE: Duration = Duration::from_millis(300);

    struct Meet<'a> {
        name: &'static str,
        read_only: bool,
        arrived: &'a AtomicUsize,
    }

    impl Tool for Meet<'_> {
        fn name(&self) -> &'static str {
            self.name
        }

        fn description(&self) -> &'static str {
            "Waits a moment for another call"
        }

        fn schema(&self) -> Schema {
            Schema::Object(Vec::new())
        }

        fn read_only(&self) -> bool {
            self.read_only
        }

        fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
            self.arrived.fetch_add(1, Ordering::SeqCst);
            let started = Instant::now();
            while started.elapsed() < PATIENCE {
                if self.arrived.load(Ordering::SeqCst) >= 2 {
                    return Ok("together".to_string());
                }
                thread::sleep(Duration::from_millis(1));
            }
            Ok("alone".to_string())
        }
    }

    struct Script;

    impl Tool for Script {
        fn name(&self) -> &'static str {
            "script"
        }

        fn description(&self) -> &'static str {
            "Calls other tools"
        }

        fn schema(&self) -> Schema {
            Schema::Object(Vec::new())
        }

        fn read_only(&self) -> bool {
            true
        }

        fn calls_tools(&self) -> bool {
            true
        }

        fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
            Err("alone".to_string())
        }

        fn run_calling(
            &self,
            _ctx: &ToolCtx,
            _args: &Value,
            calls: &dyn Calls,
        ) -> Result<Output, String> {
            let names: Vec<&str> = calls.tools().iter().map(|tool| tool.name()).collect();
            let empty = || Value::Object(Vec::new());
            let asked = [
                ("meet".to_string(), empty()),
                ("script".to_string(), empty()),
                ("meet".to_string(), empty()),
            ];
            let said: Vec<String> = calls
                .call(&asked)
                .into_iter()
                .map(|outcome| outcome.unwrap_or_else(Output::from).text)
                .collect();
            Ok(Output::from(format!(
                "{} | {}",
                names.join(","),
                said.join(" | ")
            )))
        }
    }

    #[derive(Default)]
    struct Open {
        past: Vec<String>,
        note: Option<&'static str>,
    }

    impl Control for Open {
        fn judge(&mut self, _attempt: &Attempt) -> Decision {
            Decision::Allow
        }

        fn always(&mut self, _tool: &str) {}

        fn after(&mut self, past: Past, _text: &str) -> Option<String> {
            let noted = self.note.filter(|_| past.tool == "meet");
            self.past.push(past.tool);
            noted.map(str::to_string)
        }

        fn stopping(&mut self, _text: &str) -> Option<String> {
            None
        }

        fn turn(&mut self, _made: usize) -> Result<(), String> {
            Ok(())
        }
    }

    fn played(tools: &[&dyn Tool], calls: &[&str]) -> (Vec<(String, String)>, Vec<String>) {
        played_with(tools, calls, Open::default())
    }

    fn played_with(
        tools: &[&dyn Tool],
        calls: &[&str],
        mut open: Open,
    ) -> (Vec<(String, String)>, Vec<String>) {
        let bench = Bench::default();
        let lines: Vec<String> = calls
            .iter()
            .map(|name| format!("{{\"call\":\"{name}\",\"input\":{{}}}}\n"))
            .collect();
        let mut answer: Vec<&str> = lines.iter().map(String::as_str).collect();
        answer.push("{\"done\":true}\n");
        bench.answer(200, &answer);
        bench.answer(200, &["{\"text\":\"done\"}\n{\"done\":true}\n"]);
        let (ctx, disk, screen) = (bench.ctx(), Memory::default(), Screen::default());
        let tool_ctx = ToolCtx {
            root: "/work",
            agent: "main",
            files: &disk,
            shell: &disk,
            front: &screen,
            http: &bench,
            clock: &bench,
            random: &bench,
            vault: &Shelf::default(),
        };
        let job = Job {
            link: Link {
                provider: &Lines,
                ctx: &ctx,
                model: None,
                veil: None,
            },
            model: "model-1",
            system: "Help.",
            effort: "medium",
            max_tokens: 1000,
            conversation: "c1",
            cache: Cache::Long,
            tools,
            ctx: &tool_ctx,
        };
        let mut messages = vec![said("go")];
        run(
            &job,
            &Mutex::new(Config::default()),
            &mut messages,
            &mut open,
        )
        .unwrap();
        (results(&messages[2]), open.past)
    }

    fn results(message: &Message) -> Vec<(String, String)> {
        let each = |block: &Block| match block {
            Block::ToolResult { id, content, .. } => Some((id.clone(), content.clone())),
            _ => None,
        };
        message.blocks.iter().filter_map(each).collect()
    }

    #[test]
    fn calls_that_only_read_run_at_the_same_time_and_are_recorded_in_order() {
        let arrived = AtomicUsize::new(0);
        let meet = Meet {
            name: "meet",
            read_only: true,
            arrived: &arrived,
        };
        let (results, past) = played(&[&meet], &["meet", "meet"]);
        let said: Vec<&str> = results.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(said, vec!["together", "together"]);
        assert_eq!(past, vec!["meet", "meet"]);
    }

    #[test]
    fn a_batch_with_a_call_that_changes_things_runs_one_call_at_a_time() {
        let arrived = AtomicUsize::new(0);
        let read = Meet {
            name: "meet",
            read_only: true,
            arrived: &arrived,
        };
        let write = Meet {
            name: "meet_write",
            read_only: false,
            arrived: &arrived,
        };
        let (results, _) = played(&[&read, &write], &["meet", "meet_write"]);
        assert_eq!(results[0].1, "alone");
    }

    #[test]
    fn an_unknown_tool_in_a_batch_is_reported_without_stopping_the_others() {
        let arrived = AtomicUsize::new(0);
        let meet = Meet {
            name: "meet",
            read_only: true,
            arrived: &arrived,
        };
        let (results, _) = played(&[&meet], &["meet", "nothing"]);
        assert_eq!(results[0].1, "alone");
        assert!(results[1].1.contains("there is no tool named nothing"));
    }

    #[test]
    fn a_script_calls_tools_through_the_same_path_and_never_itself() {
        let arrived = AtomicUsize::new(0);
        let meet = Meet {
            name: "meet",
            read_only: true,
            arrived: &arrived,
        };
        let (results, past) = played(&[&meet, &Script], &["script"]);
        assert_eq!(
            results[0].1,
            "meet | together | a script cannot start another script; call the tools it needs directly | together"
        );
        assert_eq!(past, vec!["meet", "meet", "script"]);
    }

    #[test]
    fn a_script_gets_each_call_without_its_note_and_its_own_result_carries_the_note_once() {
        let arrived = AtomicUsize::new(0);
        let meet = Meet {
            name: "meet",
            read_only: true,
            arrived: &arrived,
        };
        let open = Open {
            note: Some("written by others"),
            ..Open::default()
        };
        let (results, _) = played_with(&[&meet, &Script], &["script"], open);
        assert_eq!(
            results[0].1,
            "meet | together | a script cannot start another script; call the tools it needs directly | together\n\nwritten by others"
        );
    }

    #[test]
    fn a_script_never_runs_beside_other_calls() {
        let arrived = AtomicUsize::new(0);
        let meet = Meet {
            name: "meet",
            read_only: true,
            arrived: &arrived,
        };
        let (results, _) = played(&[&meet, &Script], &["meet", "script"]);
        assert_eq!(results[0].1, "alone");
    }
}
