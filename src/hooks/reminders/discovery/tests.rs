use super::Discovery;
use crate::hooks::reminders::testing::Bed;
use sdk::Reminder;
use sdk::ports::Files;

#[test]
fn only_the_first_message_carries_the_discovery() {
    let bed = Bed::default();
    bed.disk.output(0, "");
    assert!(Discovery.message(&bed.ctx(), true).is_some());
    assert_eq!(Discovery.message(&bed.ctx(), false), None);
}

#[test]
fn the_discovery_lists_the_top_level_and_the_tools_found() {
    let bed = Bed::default();
    bed.disk.write("/work/package.json", "{}").unwrap();
    bed.disk.write("/work/src/main.js", "").unwrap();
    bed.disk.output(0, "node: v22.1.0\nnpm: 10.7.0\n");
    let text = Discovery.message(&bed.ctx(), true).unwrap();
    assert!(
        text.contains("Top level of the workspace: package.json, src/"),
        "{text}"
    );
    assert!(text.contains("node: v22.1.0\nnpm: 10.7.0"), "{text}");
}

#[test]
fn no_tool_found_is_said_plainly() {
    let bed = Bed::default();
    bed.disk.output(0, "\n");
    let text = Discovery.message(&bed.ctx(), true).unwrap();
    assert!(text.contains("None of the usual language tools"), "{text}");
}
