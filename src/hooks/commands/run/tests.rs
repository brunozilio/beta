use super::*;
use crate::hooks::commands::model::{Hook, When};
use crate::hooks::commands::parse::parse;
use sdk::ports::{Files, Job, Output, Progress};
use std::sync::Mutex;
use testkit::Memory;

pub struct Peeking<'a> {
    pub disk: &'a Memory,
    pub seen: Mutex<Vec<(String, String)>>,
}

impl<'a> Peeking<'a> {
    pub fn new(disk: &'a Memory) -> Self {
        Peeking {
            disk,
            seen: Mutex::new(Vec::new()),
        }
    }

    pub fn seen(&self) -> Vec<(String, String)> {
        self.seen.lock().unwrap().clone()
    }
}

impl Shell for Peeking<'_> {
    fn run_with(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
    ) -> Result<Output, String> {
        for (_, path) in env {
            let text = Files::read(self.disk, path).unwrap_or_default();
            self.seen.lock().unwrap().push((path.to_string(), text));
        }
        self.disk.run_with(command, folder, timeout_ms, env)
    }

    fn start(&self, command: &str, folder: &str) -> Result<String, String> {
        self.disk.start(command, folder)
    }

    fn read(&self, id: &str) -> Result<Progress, String> {
        Shell::read(self.disk, id)
    }

    fn stop(&self, id: &str) -> Result<Progress, String> {
        self.disk.stop(id)
    }

    fn log(&self, id: &str) -> Result<String, String> {
        self.disk.log(id)
    }

    fn jobs(&self) -> Vec<Job> {
        self.disk.jobs()
    }
}

fn hooks(text: &str) -> Vec<Hook> {
    parse(Some(&json::parse(text).unwrap())).unwrap()
}

fn ran(disk: &Memory, hooks: &[Hook], when: When, tool: Option<&str>) -> Said {
    ran_in(disk, disk, hooks, when, tool)
}

fn ran_in(
    disk: &Memory,
    shell: &dyn Shell,
    hooks: &[Hook],
    when: When,
    tool: Option<&str>,
) -> Said {
    let place = Place {
        files: disk,
        shell,
        home: "/home",
        root: "/work",
    };
    let event = Event {
        when,
        tool,
        fields: vec![("tool", string(tool.unwrap_or("")))],
    };
    run(hooks, event, &place, &|name, text| {
        Said::Context(format!("{name} read {}", text.lines().next().unwrap_or("")))
    })
}

#[test]
fn a_command_hook_gets_the_event_in_a_file_and_its_output_becomes_context() {
    let disk = Memory::default();
    let shell = Peeking::new(&disk);
    disk.output(0, "  remember the tests  \n");
    let set = hooks(r#"[{"on": "before_tool", "tool": "Bash", "command": "check"}]"#);
    let said = ran_in(&disk, &shell, &set, When::BeforeTool, Some("Bash"));
    assert_eq!(said, Said::Context("remember the tests".to_string()));
    assert_eq!(disk.commands(), vec!["check"]);
    let environments = disk.environments();
    assert_eq!(environments[0][0].0, sys::brand::variable("HOOK_EVENT"));
    let seen = shell.seen();
    assert_eq!(seen[0].0, environments[0][0].1);
    assert!(seen[0].1.contains("\"event\":\"before_tool\""));
}

#[test]
fn each_call_of_a_hook_reads_its_own_event_file_and_the_file_is_gone_afterwards() {
    let disk = Memory::default();
    let shell = Peeking::new(&disk);
    let set = hooks(r#"[{"on": "stop", "command": "check"}]"#);
    ran_in(&disk, &shell, &set, When::Stop, None);
    ran_in(&disk, &shell, &set, When::Stop, None);
    let seen = shell.seen();
    assert_eq!(seen.len(), 2);
    assert_ne!(seen[0].0, seen[1].0);
    for (path, text) in &seen {
        assert!(path.starts_with("/home/hook-event-") && path.ends_with(".json"));
        assert!(text.contains("\"event\":\"stop\""));
        assert!(!Files::exists(&disk, path), "{path} was left behind");
    }
}

#[test]
fn a_hook_of_a_repository_runs_in_its_folder_and_the_others_in_the_workspace() {
    let disk = Memory::default();
    let set = hooks(
        r#"[{"on": "stop", "command": "./hooks/check.sh", "folder": "/work/api"},
                {"on": "stop", "command": "make check"}]"#,
    );
    assert_eq!(set[0].folder.as_deref(), Some("/work/api"));
    assert_eq!(ran(&disk, &set, When::Stop, None), Said::Quiet);
    assert_eq!(disk.folders(), vec!["/work/api", "/work"]);
}

#[test]
fn a_failing_command_blocks_with_its_output_or_its_status() {
    let disk = Memory::default();
    disk.output(2, "not on main");
    disk.output(3, "");
    let set = hooks(r#"[{"on": "stop", "command": "guard"}]"#);
    let first = ran(&disk, &set, When::Stop, None);
    let second = ran(&disk, &set, When::Stop, None);
    assert_eq!(first, Said::Blocked("not on main".to_string()));
    assert_eq!(
        second,
        Said::Blocked("the hook `guard` failed with status 3".to_string())
    );
}

#[test]
fn hooks_for_another_event_or_tool_do_not_run_and_the_first_block_stops_the_rest() {
    let disk = Memory::default();
    let set = hooks(
        r#"[{"on": "before_tool", "tool": "Edit", "command": "a"},
                {"on": "after_tool", "command": "b"}]"#,
    );
    assert_eq!(
        ran(&disk, &set, When::BeforeTool, Some("Bash")),
        Said::Quiet
    );
    assert!(disk.commands().is_empty());
    disk.output(1, "no");
    let both = hooks(r#"[{"on": "prompt", "command": "a"}, {"on": "prompt", "agent": "checker"}]"#);
    assert_eq!(
        ran(&disk, &both, When::Prompt, None),
        Said::Blocked("no".to_string())
    );
    assert_eq!(disk.commands().len(), 1);
}

#[test]
fn an_agent_hook_is_handed_its_prompt_and_the_answers_of_all_hooks_are_joined() {
    let disk = Memory::default();
    disk.output(0, "from the command");
    let set = hooks(
        r#"[{"on": "prompt", "command": "a"},
                {"on": "prompt", "agent": "checker", "prompt": "Look closely."}]"#,
    );
    assert_eq!(
        ran(&disk, &set, When::Prompt, None),
        Said::Context("from the command\n\nchecker read Look closely.".to_string())
    );
}

#[test]
fn an_answer_starting_with_block_blocks_with_the_reason() {
    assert_eq!(
        answer("BLOCK: no tests"),
        Said::Blocked("no tests".to_string())
    );
    assert_eq!(answer("  "), Said::Quiet);
    assert_eq!(answer("fine"), Said::Context("fine".to_string()));
}
