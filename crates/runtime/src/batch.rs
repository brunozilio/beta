use crate::call::{Call, Ready, block};
use crate::run::{Control, Job};
use sdk::{Block, Output};
use std::thread;

const STOPPED: &str = "the tool stopped unexpectedly; try the call again on its own";

pub(crate) fn results(job: &Job, calls: &[Call], control: &mut dyn Control) -> Vec<Block> {
    let together = calls.len() > 1 && calls.iter().all(|call| job.concurrent(call));
    if !together {
        return calls.iter().map(|call| job.result(call, control)).collect();
    }
    let ready: Vec<Result<Ready, String>> =
        calls.iter().map(|call| job.ready(call, control)).collect();
    let ran = run_together(job, calls, &ready);
    let finished = calls.iter().zip(ready).zip(ran);
    finished
        .map(|((call, ready), outcome)| {
            let attempted = ready.and_then(|ready| job.finish(call, &ready, outcome, control));
            block(call, attempted)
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
    use sdk::{Attempt, Block, Cache, Config, Decision, Message, Past, Tool, ToolCtx};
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

    #[derive(Default)]
    struct Open {
        past: Vec<String>,
    }

    impl Control for Open {
        fn judge(&mut self, _attempt: &Attempt) -> Decision {
            Decision::Allow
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

    fn played(tools: &[&dyn Tool], calls: &[&str]) -> (Vec<(String, String)>, Vec<String>) {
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
        let (mut messages, mut open) = (vec![said("go")], Open::default());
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
}
