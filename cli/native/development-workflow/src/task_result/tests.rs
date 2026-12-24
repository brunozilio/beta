use super::TaskResult;
use sdk::Tool;
use testkit::{Rig, args};

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>"#;

fn told(rig: &Rig, input: &str) -> Result<String, String> {
    TaskResult.run(&rig.ctx(), &args(input))
}

#[test]
fn a_finished_piece_is_delivered_from_the_results_folder() {
    let rig = Rig::new()
        .with_file("/work/results/a.svg", SVG)
        .with_file("/work/results/b.svg", SVG);
    let input = r##"{"kind":"image","caption":"Hello\n#cold","files":[{"path":"results/a.svg","name":"The glass"},{"path":"/work/results/b.svg"}]}"##;
    assert!(told(&rig, input).unwrap().contains("the image in 2 files"));
    assert!(TaskResult.schema().validate(&args(input)).is_ok());
    assert!(TaskResult.read_only() && TaskResult.main_only() && !TaskResult.edits());
}

#[test]
fn a_kind_alone_says_what_the_task_asks_for() {
    let rig = Rig::new();
    let code = told(&rig, r#"{"kind":"code"}"#).unwrap();
    assert!(code.contains("a change in the code") && code.contains("End the turn"));
    let video = told(&rig, r#"{"kind":"video","files":[]}"#).unwrap();
    assert!(video.contains("a finished video"));
}

#[test]
fn what_the_board_could_not_show_is_refused_with_what_to_do() {
    let rig = Rig::new()
        .with_file("/work/results/a.svg", SVG)
        .with_file("/work/results/b.svg", "<svg")
        .with_file("/work/app/logo.svg", SVG);
    let refused = |input: &str| told(&rig, input).unwrap_err();
    let image = |path: &str| {
        refused(&format!(
            r#"{{"kind":"image","files":[{{"path":"{path}"}}]}}"#
        ))
    };
    assert!(image("app/logo.svg").contains("not inside /work/results/"));
    assert!(image("results/../app/logo.svg").contains("plain path"));
    assert!(image("results/none.svg").contains("cannot be read"));
    assert!(image("results/b.svg").contains("never closes"));
    assert!(refused(r#"{"kind":"poster"}"#).contains("image, video, document or code"));
    assert!(refused(r#"{"kind":"video","files":[{"path":"results/a.svg"}]}"#).contains("seconds"));
    assert!(refused(r#"{"kind":"code","files":[{"path":"a"}]}"#).contains("commits"));
    let two = r#"{"kind":"document","files":[{"path":"a.md"},{"path":"b.md"}]}"#;
    assert!(refused(two).contains("one file"));
}
