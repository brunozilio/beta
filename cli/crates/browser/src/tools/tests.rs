use super::*;

fn tool(name: &str) -> Box<dyn Tool> {
    let found = tools(None).into_iter().find(|tool| tool.name() == name);
    found.unwrap()
}

#[test]
fn an_upload_declares_its_files_so_the_guards_judge_them() {
    let input =
        json::parse(r#"{"paths":["/work/.env","/work/report.pdf"],"ref":"ref_1"}"#).unwrap();
    let upload = tool("file_upload");
    assert_eq!(upload.paths(&input), vec!["/work/.env", "/work/report.pdf"]);
    assert!(!upload.edits());
    assert!(!upload.read_only_for(&input));
}

#[test]
fn an_upload_inside_a_batch_declares_its_files_too() {
    let input = json::parse(
        r#"{"actions":[
            {"name":"navigate","input":{"url":"https://example.com","tabId":1}},
            {"name":"file_upload","input":{"paths":["/work/.env"],"tabId":1}}
        ]}"#,
    )
    .unwrap();
    assert_eq!(tool("browser_batch").paths(&input), vec!["/work/.env"]);
}

#[test]
fn a_tool_that_uploads_nothing_declares_no_path() {
    let input = json::parse(r#"{"paths":["/work/.env"],"url":"https://example.com"}"#).unwrap();
    assert!(tool("navigate").paths(&input).is_empty());
}
