use super::*;
use crate::hooks::commands::model::{Hook, When};
use crate::hooks::commands::parse::parse;
use sdk::ports::Files;
use testkit::Memory;

fn hooks(text: &str) -> Vec<Hook> {
    parse(Some(&json::parse(text).unwrap())).unwrap()
}

fn ran(disk: &Memory, hooks: &[Hook], when: When, tool: Option<&str>) -> Said {
    let place = Place {
        files: disk,
        shell: disk,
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
    disk.output(0, "  remember the tests  \n");
    let set = hooks(r#"[{"on": "before_tool", "tool": "Bash", "command": "check"}]"#);
    let said = ran(&disk, &set, When::BeforeTool, Some("Bash"));
    assert_eq!(said, Said::Context("remember the tests".to_string()));
    assert_eq!(disk.commands(), vec!["check"]);
    let given = vec![(
        sys::brand::variable("HOOK_EVENT"),
        "/home/hook-event.json".to_string(),
    )];
    assert_eq!(disk.environments(), vec![given]);
    let event = Files::read(&disk, "/home/hook-event.json").unwrap();
    assert!(event.contains("\"event\":\"before_tool\""));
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
