use super::lookup::current;
use super::wire::{Wire, address, answer, sealed};
use super::{Kind, Shared, field};
use crate::tools::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const MOST: usize = 25 * 1024 * 1024;
const KEPT: [&str; 6] = [
    "authorization",
    "cookie",
    "host",
    "content-type",
    "content-length",
    "transfer-encoding",
];
const TYPES: [(&str, &str); 14] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("svg", "image/svg+xml"),
    ("pdf", "application/pdf"),
    ("txt", "text/plain"),
    ("md", "text/markdown"),
    ("csv", "text/csv"),
    ("json", "application/json"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    ("zip", "application/zip"),
];

pub struct ConnectorAttach {
    pub services: Shared,
}

impl Tool for ConnectorAttach {
    fn name(&self) -> &'static str {
        "connector_attach"
    }

    fn description(&self) -> &'static str {
        "Send a file from the workspace to a REST service the person connected, as a multipart/form-data POST, such as an attachment to a task. Use connector_get with no arguments to list the services and read where a file goes. The credentials are added for you and never shown."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("service", Schema::String, "Name of the service"),
            required(
                "path",
                Schema::String,
                "Path on the service, starting with /",
            ),
            required("file", Schema::String, "The file to send, in the workspace"),
            optional(
                "field",
                Schema::String,
                "Name of the form field that carries the file (file by default)",
            ),
            optional(
                "header",
                Schema::String,
                "One more header the service's description asks for, as `Name: value`",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn edits(&self) -> bool {
        false
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "file")
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let service = current(
            ctx,
            &self.services,
            args::filled(input, "service")?,
            Kind::Rest,
        )?;
        let url = address(&service, args::filled(input, "path")?)?;
        let file = args::path(ctx, input, "file")?;
        let bytes = ctx.files.read_bytes(&file)?;
        if bytes.len() > MOST {
            return Err(format!(
                "{file} has {} bytes, over the 25 MB sent; send a smaller file or a link to it",
                bytes.len()
            ));
        }
        let boundary = format!("{}{}", sys::brand::name(), ctx.random.token(24));
        let form = format!("multipart/form-data; boundary={boundary}");
        let mut sent = vec![
            ("Accept", "application/json"),
            ("Content-Type", form.as_str()),
        ];
        let asked = extra(field(input, "header"))?;
        if let Some((name, value)) = &asked {
            sent.push((name.as_str(), value.as_str()));
        }
        let headers = sealed(
            &Wire::of(ctx, self.services.signers()),
            &service,
            ("POST", &url),
            &sent,
        )?;
        let name = match field(input, "field") {
            "" => "file",
            given => given,
        };
        let body = multipart(&boundary, &plain(name), &file, &bytes);
        answer(&ctx.http.post_bytes(&url, &headers, &body)?)
    }
}

fn extra(given: &str) -> Result<Option<(String, String)>, String> {
    if given.trim().is_empty() {
        return Ok(None);
    }
    let (name, value) = given
        .split_once(':')
        .ok_or("header is not `Name: value`; write it that way or leave it out")?;
    let (name, value) = (name.trim(), value.trim());
    let odd = |letter: char| letter.is_control() || letter.is_whitespace();
    if name.is_empty() || name.contains(odd) || value.contains(char::is_control) {
        return Err("header has an empty name or a control character; fix it".to_string());
    }
    if KEPT.contains(&name.to_ascii_lowercase().as_str()) {
        return Err(format!(
            "`{name}` is set for you and cannot be given; leave it out"
        ));
    }
    Ok(Some((name.to_string(), value.to_string())))
}

fn plain(text: &str) -> String {
    text.chars()
        .filter(|letter| !letter.is_control() && !matches!(letter, '"' | '\\'))
        .collect()
}

fn kind(file: &str) -> &'static str {
    let extension = file.rsplit_once('.').map_or("", |(_, after)| after);
    TYPES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(extension))
        .map_or("application/octet-stream", |(_, kind)| kind)
}

fn multipart(boundary: &str, field: &str, file: &str, bytes: &[u8]) -> Vec<u8> {
    let name = plain(file.rsplit('/').next().unwrap_or(file));
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: {}\r\n\r\n",
        kind(file)
    );
    let mut body = head.into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[cfg(test)]
mod tests {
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
}
