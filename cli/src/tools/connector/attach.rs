use super::lookup::changing;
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
        "ConnectorAttach"
    }

    fn description(&self) -> &'static str {
        "Send a file from the workspace to a REST service the person connected, as a multipart/form-data POST, such as an attachment to a task. Use ConnectorGet with no arguments to list the services and read where a file goes. The credentials are added for you and never shown."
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
        let service = changing(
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
mod tests;
