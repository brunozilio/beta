use super::{Elsewhere, prepared, sent, settled};
use json::Value;

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn files_are_read_where_the_workspace_is_and_only_from_it() {
    let root = std::env::temp_dir().join(format!("relayed-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("note.txt"), "hi").unwrap();
    let path = root.join("note.txt").display().to_string();
    let input = parsed(&format!(
        r#"{{"actions":[{{"name":"file_upload","input":{{"paths":["{path}"]}}}}]}}"#
    ));
    let made = prepared(&root, "browser_batch", &input).unwrap();
    assert!(made.to_json().contains("\"data\":\"aGk=\""));
    std::fs::write(root.join("big.bin"), vec![0; 3 * 1024 * 1024]).unwrap();
    let big = root.join("big.bin").display().to_string();
    let one = format!(r#"{{"name":"file_upload","input":{{"paths":["{big}"]}}}}"#);
    let twice = parsed(&format!(r#"{{"actions":[{one},{one}]}}"#));
    let refused = prepared(&root, "browser_batch", &twice);
    assert!(refused.unwrap_err().contains("this batch"));
    let outside = parsed(r#"{"paths":["/etc/hostname"]}"#);
    assert!(prepared(&root, "file_upload", &outside).is_err());
    let answer = parsed(r#"{"content":[{"type":"image","mimeType":"image/png","data":"aGk="}]}"#);
    let asked = parsed(r#"{"save_to_disk":true}"#);
    let kept = settled(&root, ("computer", &asked), answer.clone());
    assert!(kept.to_json().contains("Saved to:"));
    let plain = settled(&root, ("computer", &Value::Null), answer.clone());
    assert_eq!(plain, answer);
    std::fs::remove_dir_all(&root).unwrap();
}

struct Sent(std::sync::Mutex<Option<Value>>);

impl Elsewhere for Sent {
    fn call(&self, _: &str, input: &Value, _: &dyn Fn() -> bool) -> Result<Value, String> {
        *self.0.lock().unwrap() = Some(input.clone());
        Ok(Value::Null)
    }
}

#[test]
fn a_call_sent_elsewhere_carries_the_content_of_its_files() {
    let root = std::env::temp_dir().join(format!("sent-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "hi").unwrap();
    let path = root.join("a.txt").display().to_string();
    let args = parsed(&format!(r#"{{"paths":["{path}"]}}"#));
    let far = Sent(Default::default());
    sent(&far, &root, ("file_upload", &args), &|| false).unwrap();
    let told = far.0.lock().unwrap().clone().unwrap().to_json();
    assert!(
        told.contains("\"files\"") && told.contains("aGk="),
        "{told}"
    );
    std::fs::remove_dir_all(&root).unwrap();
}
