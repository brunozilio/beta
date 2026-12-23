use builtin::tools::args::resolve;
use checked::{Given, checked};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};
use toolbox::pieces::{CODE, DOCUMENT, FILES, FOLDER, IMAGE, VIDEO, ending, fits};

pub struct TaskResult;

const KINDS: [&str; 4] = [IMAGE, VIDEO, DOCUMENT, CODE];

fn file() -> Schema {
    Schema::Object(vec![
        required(
            "path",
            Schema::String,
            "The file, inside the results folder of the task's folder",
        ),
        optional(
            "name",
            Schema::String,
            "What tells it from the others in two or three words: the idea of a version, the subject of a scene",
        ),
        optional(
            "seconds",
            Schema::Integer,
            "How long the scene lasts; required for each SVG scene of a video",
        ),
    ])
}

fn written(ctx: &ToolCtx, given: &Given) -> Result<(), String> {
    let folder = ctx.files.real(&resolve(ctx.root, FOLDER));
    for piece in &given.files {
        let path = resolve(ctx.root, &piece.path);
        let why = |why: String| format!("{} {why}; fix it and call TaskResult again", piece.path);
        if !ctx.files.real(&path).starts_with(&format!("{folder}/")) {
            return Err(why(format!("is not inside {folder}/")));
        }
        let bytes = ctx
            .files
            .read_bytes(&path)
            .map_err(|_| why("cannot be read".to_string()))?;
        let kind = ending(&piece.path).unwrap_or("");
        fits(&given.kind, kind, &bytes).map_err(why)?;
    }
    Ok(())
}

impl Tool for TaskResult {
    fn name(&self) -> &'static str {
        toolbox::pieces::TOOL
    }

    fn description(&self) -> &'static str {
        "Only in a task of the board. When the task asks for a finished image, video or document rather than a change in the code, deliver it: the kind, the files in the order to show them and, for a post, its caption. The board keeps a copy of each file and shows it large beside the conversation, and what was delivered before stays there. A file that would not be shown as it should is refused with the reason. With a kind and no files it only says what the task really asks for, code included, when that is not how the task was taken; the board then starts it again the right way, so end the turn after it."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "kind",
                Schema::Choice(&KINDS),
                "What the task asks for: image, video, document, or code for a change in the application",
            ),
            optional(
                "files",
                Schema::List(Box::new(file()), 0, FILES),
                "The finished files: the versions of an image, the scenes of a video in order, or the one file of a document",
            ),
            optional(
                "caption",
                Schema::String,
                "The text published with a post, ready to paste",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn main_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let given = checked(input)?;
        written(ctx, &given)?;
        Ok(match (given.files.len(), given.kind.as_str()) {
            (0, CODE) => "Noted: this task asks for a change in the code. End the turn now; the board starts it that way.".to_string(),
            (0, kind) => format!("Noted: this task asks for a finished {kind}. End the turn now; the board starts it that way."),
            (count, kind) => format!("Delivered the {kind} in {count} files. The board shows it when this turn ends."),
        })
    }
}

mod checked;

#[cfg(test)]
mod tests;
