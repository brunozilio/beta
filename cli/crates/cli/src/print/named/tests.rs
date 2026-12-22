use super::Names;
use sdk::Show;

fn called(names: &Names, id: &str, name: &str, args: &str) {
    let args = json::parse(args).unwrap();
    let preview = None;
    names.show(&Show::Call {
        id,
        name,
        args: &args,
        preview,
    });
}

fn answered(names: &Names, id: &str, text: &str) {
    names.show(&Show::Result {
        id,
        name: "",
        ok: true,
        text,
        preview: None,
    });
}

#[test]
fn a_job_is_named_by_what_started_it_when_its_command_says_little() {
    let names = Names::default();
    called(&names, "c1", "Monitor", r#"{"description":"the log"}"#);
    called(&names, "c2", "WorkflowRun", r#"{"workflow":"nightly"}"#);
    called(&names, "c3", "Bash", r#"{"command":"make"}"#);
    answered(
        &names,
        "c2",
        "Started the run r of nightly in the background (job bg_2).",
    );
    answered(
        &names,
        "c1",
        "Monitoring bg_1. Its new lines will reach you",
    );
    answered(&names, "c3", "Started bg_3 in the background.");
    assert_eq!(names.of("bg_1").as_deref(), Some("the log"));
    assert_eq!(names.of("bg_2").as_deref(), Some("nightly"));
    assert_eq!(names.of("bg_3"), None);
}
