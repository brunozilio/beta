use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Image, Output, Tool, ToolCtx};

const LINES: usize = 2000;
const PICTURE_BYTES: usize = 5_000_000;
const PAGES: usize = 20;
const FIRST_PAGES: usize = 10;
const NO_PDF: &str = "reading a PDF needs pdftotext (from poppler); install it, such as with brew install poppler or apt install poppler-utils";
const PICTURES: [(&str, &str); 5] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
];
const LINE_CHARS: usize = 2000;

pub struct ReadFile;

impl Tool for ReadFile {
    fn name(&self) -> &'static str {
        "Read"
    }

    fn description(&self) -> &'static str {
        "Read a text file and return its lines numbered from 1, or show an image file (PNG, JPEG, GIF, WebP) to you, or give the text of a PDF's pages (pages \"1-5\", at most 20 at a time; the first 10 without it). Up to 2000 lines are read from the start; for a longer file pass offset (the line to start from) and limit (how many lines). A line longer than 2000 characters is cut. The path may be absolute or relative to the project root."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "file_path",
                Schema::String,
                "The path to the file to read, absolute or relative to the project root",
            ),
            optional(
                "offset",
                Schema::Integer,
                "The line number to start reading from, counted from 1. Only give it when the file is too large to read at once",
            ),
            optional(
                "limit",
                Schema::Integer,
                "The number of lines to read. Only give it when the file is too large to read at once",
            ),
            optional(
                "pages",
                Schema::String,
                "Page range for a PDF, such as \"1-5\", \"3\" or \"10-20\"; at most 20 pages a request",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let path = args::landing(ctx, args::filled(input, "file_path")?);
        let text = ctx.files.read(&path)?;
        let offset = args::count(input, "offset")?.unwrap_or(1).max(1);
        let limit = args::count(input, "limit")?.unwrap_or(LINES).max(1);
        Ok(numbered(&text, offset, limit))
    }

    fn run_output(&self, ctx: &ToolCtx, input: &Value) -> Result<Output, String> {
        let path = args::landing(ctx, args::filled(input, "file_path")?);
        if path.to_ascii_lowercase().ends_with(".pdf") {
            return document(ctx, &path, input.get("pages").and_then(Value::as_str))
                .map(Output::from);
        }
        match picture(&path) {
            Some(media_type) => shown(ctx, &path, media_type),
            None => self.run(ctx, input).map(Output::from),
        }
    }

    fn run_whole(&self, ctx: &ToolCtx, input: &Value) -> Result<Output, String> {
        let path = args::landing(ctx, args::filled(input, "file_path")?);
        if picture(&path).is_some() {
            return Err(format!(
                "{path} is an image, which a script cannot hold; call Read on it directly, outside REPL, to see it"
            ));
        }
        if path.to_ascii_lowercase().ends_with(".pdf") {
            return self.run_output(ctx, input);
        }
        ctx.files.read(&path).map(Output::from)
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "file_path")
    }

    fn declared(&self, ctx: &ToolCtx, input: &Value) -> Vec<String> {
        super::judged::declared(ctx, &self.paths(input))
    }
}

fn range(pages: Option<&str>) -> Result<(usize, usize), String> {
    let Some(pages) = pages.map(str::trim).filter(|pages| !pages.is_empty()) else {
        return Ok((1, FIRST_PAGES));
    };
    let wrong = || format!("pages {pages:?} is not a range; give one such as \"1-5\" or \"3\"");
    let (from, to) = match pages.split_once('-') {
        Some((from, to)) => (
            from.trim().parse().map_err(|_| wrong())?,
            to.trim().parse().map_err(|_| wrong())?,
        ),
        None => {
            let page: usize = pages.parse().map_err(|_| wrong())?;
            (page, page)
        }
    };
    if from == 0 || to < from {
        return Err(wrong());
    }
    if to - from + 1 > PAGES {
        return Err(format!(
            "pages {pages} asks for {} pages; read at most {PAGES} at a time",
            to - from + 1
        ));
    }
    Ok((from, to))
}

fn document(ctx: &ToolCtx, path: &str, pages: Option<&str>) -> Result<String, String> {
    let (from, to) = range(pages)?;
    let quoted = format!("'{}'", path.replace('\'', "'\\''"));
    let command = format!("pdftotext -layout -f {from} -l {to} {quoted} -");
    let ran = ctx.shell.run(&command, ctx.root, 60_000)?;
    match ran.status {
        0 => Ok(format!("{path}, pages {from} to {to}:\n{}", ran.text)),
        127 => Err(NO_PDF.to_string()),
        status => Err(format!(
            "pdftotext could not read {path} (status {status}): {}",
            ran.text.trim()
        )),
    }
}

fn picture(path: &str) -> Option<&'static str> {
    let ending = path.rsplit_once('.')?.1.to_ascii_lowercase();
    let found = PICTURES.iter().find(|(known, _)| *known == ending);
    found.map(|(_, media_type)| *media_type)
}

fn shown(ctx: &ToolCtx, path: &str, media_type: &str) -> Result<Output, String> {
    let bytes = ctx.files.read_bytes(path)?;
    if bytes.len() > PICTURE_BYTES {
        return Err(format!(
            "{path} is {} bytes, more than the {PICTURE_BYTES} an image may have; resize it first",
            bytes.len()
        ));
    }
    Ok(Output {
        text: format!("Read the image {path} ({} bytes)", bytes.len()),
        images: vec![Image {
            media_type: media_type.to_string(),
            data: encoding::base64::encode(&bytes),
        }],
    })
}

fn numbered(text: &str, offset: usize, limit: usize) -> String {
    let total = text.lines().count();
    if total == 0 {
        return "(empty file)".into();
    }
    if offset > total {
        return format!("(the file has {total} lines; offset {offset} is past its end)");
    }
    let shown: Vec<String> = text
        .lines()
        .enumerate()
        .skip(offset - 1)
        .take(limit)
        .map(|(index, line)| format!("{:>6}\t{}", index + 1, cut(line)))
        .collect();
    let last = offset - 1 + shown.len();
    let mut out = shown.join("\n");
    if last < total {
        out.push('\n');
        out.push_str(&format!(
            "... {} more lines; read on with offset {}",
            total - last,
            last + 1
        ));
    }
    out
}

fn cut(line: &str) -> String {
    match line.char_indices().nth(LINE_CHARS) {
        Some((at, _)) => format!("{}... (line cut)", &line[..at]),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests;
