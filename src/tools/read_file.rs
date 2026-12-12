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
        let path = args::path(ctx, input, "file_path")?;
        let text = ctx.files.read(&path)?;
        let offset = args::count(input, "offset")?.unwrap_or(1).max(1);
        let limit = args::count(input, "limit")?.unwrap_or(LINES).max(1);
        Ok(numbered(&text, offset, limit))
    }

    fn run_output(&self, ctx: &ToolCtx, input: &Value) -> Result<Output, String> {
        let path = args::path(ctx, input, "file_path")?;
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
        let path = args::path(ctx, input, "file_path")?;
        ctx.files.read(&path).map(Output::from)
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "file_path")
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
        out.push_str(&format!(
            "\n... {} more lines; read on with offset {}",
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
mod tests {
    use super::*;
    use testkit::{Rig, args};

    fn rig() -> Rig {
        Rig::new().with_file("/work/a.txt", "one\ntwo\nthree\n")
    }

    #[test]
    fn reads_with_line_numbers_from_a_relative_path() {
        let rig = rig();
        let out = ReadFile
            .run(&rig.ctx(), &args(r#"{"file_path":"a.txt"}"#))
            .unwrap();
        assert_eq!(out, "     1\tone\n     2\ttwo\n     3\tthree");
    }

    #[test]
    fn a_long_file_is_read_in_parts_from_an_offset() {
        let text: String = (1..=3000).map(|n| format!("line {n}\n")).collect();
        let rig = Rig::new().with_file("/work/big.txt", &text);
        let first = ReadFile
            .run(&rig.ctx(), &args(r#"{"file_path":"big.txt"}"#))
            .unwrap();
        assert_eq!(first.lines().count(), 2001);
        assert!(first.ends_with("... 1000 more lines; read on with offset 2001"));
        let part = ReadFile
            .run(
                &rig.ctx(),
                &args(r#"{"file_path":"big.txt","offset":2,"limit":1}"#),
            )
            .unwrap();
        assert_eq!(
            part,
            "     2\tline 2\n... 2998 more lines; read on with offset 3"
        );
        let past = ReadFile.run(
            &rig.ctx(),
            &args(r#"{"file_path":"big.txt","offset":4000}"#),
        );
        assert!(past.unwrap().contains("past its end"));
    }

    #[test]
    fn a_script_reads_the_text_itself() {
        let rig = rig();
        let whole = ReadFile
            .run_whole(&rig.ctx(), &args(r#"{"file_path":"a.txt"}"#))
            .unwrap();
        assert_eq!(whole.text, "one\ntwo\nthree\n");
    }

    #[test]
    fn an_image_is_shown_to_the_model() {
        let rig = Rig::new().with_file("/work/shot.png", "PNGDATA");
        let out = ReadFile
            .run_output(&rig.ctx(), &args(r#"{"file_path":"shot.png"}"#))
            .unwrap();
        assert_eq!(out.text, "Read the image /work/shot.png (7 bytes)");
        assert_eq!(out.images[0].media_type, "image/png");
        assert_eq!(out.images[0].data, encoding::base64::encode(b"PNGDATA"));
    }

    #[test]
    fn a_pdf_gives_the_text_of_its_pages() {
        let said = |status: i32, text: &str| {
            Ok(sdk::ports::Output {
                status,
                text: text.to_string(),
            })
        };
        let rig = Rig::new()
            .shell_says(said(0, "Chapter one"))
            .shell_says(said(127, "sh: pdftotext: not found"));
        let input = args(r#"{"file_path":"book.pdf","pages":"3-4"}"#);
        let out = ReadFile.run_output(&rig.ctx(), &input).unwrap();
        assert_eq!(out.text, "/work/book.pdf, pages 3 to 4:\nChapter one");
        let calls = rig.shell.calls.lock().unwrap().clone();
        assert_eq!(calls[0].0, "pdftotext -layout -f 3 -l 4 '/work/book.pdf' -");
        let missing = ReadFile.run_output(&rig.ctx(), &input).unwrap_err();
        assert!(missing.contains("needs pdftotext"));
        assert!(range(Some("1-30")).unwrap_err().contains("at most 20"));
        assert!(range(Some("x")).is_err());
        assert_eq!(range(None), Ok((1, 10)));
    }

    #[test]
    fn a_very_long_line_is_cut() {
        let rig = Rig::new().with_file("/work/wide.txt", &"x".repeat(2500));
        let out = ReadFile
            .run(&rig.ctx(), &args(r#"{"file_path":"wide.txt"}"#))
            .unwrap();
        assert!(out.ends_with("... (line cut)") && out.len() < 2100);
    }

    #[test]
    fn a_missing_file_reports_the_resolved_path() {
        let rig = rig();
        let err = ReadFile
            .run(&rig.ctx(), &args(r#"{"file_path":"b.txt"}"#))
            .unwrap_err();
        assert!(err.contains("/work/b.txt"));
    }

    #[test]
    fn an_empty_path_says_what_to_pass() {
        let rig = rig();
        let err = ReadFile
            .run(&rig.ctx(), &args(r#"{"file_path":""}"#))
            .unwrap_err();
        assert!(err.contains("non-empty"));
    }

    #[test]
    fn is_read_only_and_exposes_its_path() {
        assert!(ReadFile.read_only());
        assert_eq!(
            ReadFile.paths(&args(r#"{"file_path":"a.txt"}"#)),
            vec!["a.txt"]
        );
    }
}
