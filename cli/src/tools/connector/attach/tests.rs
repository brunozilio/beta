use super::{extra, kind, multipart};
use crate::tools::connector::testing::offered_tools;
use testkit::{Rig, args};

#[test]
fn a_file_goes_as_one_form_part_with_its_name_its_type_and_the_asked_header() {
    let rig = Rig::new()
        .with_file("/work/design/flow.png", "PNG")
        .http_says(200, r#"[{"id":"10"}]"#);
    let tool = &offered_tools()[3];
    assert!(!tool.read_only() && !tool.edits());
    let input = args(
        r#"{"service":"jira","path":"/rest/api/2/issue/T-1/attachments","file":"design/flow.png","header":"X-Check: no"}"#,
    );
    assert_eq!(tool.paths(&input), vec!["design/flow.png"]);
    assert_eq!(tool.run(&rig.ctx(), &input).unwrap(), r#"[{"id":"10"}]"#);
    let calls = rig.http.calls.lock().unwrap();
    let (url, headers, body) = &calls[0];
    assert_eq!(url, "https://jira.test/rest/api/2/issue/T-1/attachments");
    let header = |name: &str| {
        headers
            .iter()
            .find(|(sent, _)| sent == name)
            .map(|(_, value)| value.clone())
    };
    assert_eq!(header("X-Check").as_deref(), Some("no"));
    let form = header("Content-Type").unwrap();
    let boundary = form.strip_prefix("multipart/form-data; boundary=").unwrap();
    assert!(body.starts_with(&format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"flow.png\"\r\nContent-Type: image/png\r\n\r\nPNG\r\n--{boundary}--")), "{body}");
    assert!(header("Authorization").is_some());
}

#[test]
fn credentials_and_framing_headers_cannot_be_given_and_odd_ones_are_refused() {
    assert!(extra("Authorization: Bearer x").is_err());
    assert!(extra("content-type: text/plain").is_err());
    assert!(extra("no colon").is_err());
    assert!(extra("X-A: b\nX-B: c").is_err());
    assert_eq!(extra(""), Ok(None));
}

#[test]
fn a_name_cannot_break_the_form_and_unknown_files_are_plain_bytes() {
    let body = multipart("b", "file", "/w/a\"b\r\n.PDF", b"x");
    let text = String::from_utf8_lossy(&body);
    assert!(
        text.contains("filename=\"ab.PDF\"\r\nContent-Type: application/pdf"),
        "{text}"
    );
    assert_eq!(kind("/w/archive.tar"), "application/octet-stream");
}
