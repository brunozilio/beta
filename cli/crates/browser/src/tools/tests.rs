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

struct Sent(std::sync::Mutex<Option<Value>>);

impl Elsewhere for Sent {
    fn call(&self, _: &str, input: &Value, _: &dyn Fn() -> bool) -> Option<Result<Value, String>> {
        *self.0.lock().unwrap() = Some(input.clone());
        Some(Ok(Value::Null))
    }
}

#[test]
fn a_call_sent_elsewhere_carries_the_content_of_its_files() {
    let root = std::env::temp_dir().join(format!("sent-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "hi").unwrap();
    let path = root.join("a.txt").display().to_string();
    let args = json::parse(&format!(r#"{{"paths":["{path}"]}}"#)).unwrap();
    let far = Sent(Default::default());
    sent(&far, &root, ("file_upload", &args), &|| false);
    let told = far.0.lock().unwrap().clone().unwrap().to_json();
    assert!(
        told.contains("\"files\"") && told.contains("aGk="),
        "{told}"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_tool_that_uploads_nothing_declares_no_path() {
    let input = json::parse(r#"{"paths":["/work/.env"],"url":"https://example.com"}"#).unwrap();
    assert!(tool("navigate").paths(&input).is_empty());
}
