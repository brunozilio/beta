use builtin::tools::args::resolve;
use checked::{CAPTURES, CHANGES, CLUSTERS, FILES, FLOWS, STEPS, TOUCHES, checked};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

pub struct ReviewMap;

fn texts(least: usize, most: usize) -> Schema {
    Schema::List(Box::new(Schema::String), least, most)
}

fn flow() -> Schema {
    Schema::Object(vec![
        required(
            "name",
            Schema::String,
            "The flow a person goes through, such as Checkout with a saved card, 60 characters at most",
        ),
        required(
            "steps",
            texts(1, STEPS),
            "Its steps in order, each a short line of 140 characters at most",
        ),
    ])
}

fn touch() -> Schema {
    Schema::Object(vec![
        required("flow", Schema::String, "The name of one of its flows"),
        required(
            "step",
            Schema::Integer,
            "The number of the step it changes in that flow, from 1",
        ),
    ])
}

fn capture() -> Schema {
    Schema::Object(vec![
        optional(
            "before",
            Schema::String,
            "A screenshot, or an MP4 or WebM recording, of the interface before the change, relative to the workspace",
        ),
        optional(
            "after",
            Schema::String,
            "A screenshot, or an MP4 or WebM recording, of the interface after the change, relative to the workspace; record when the change is motion, a transition or a sequence of steps",
        ),
        optional(
            "caption",
            Schema::String,
            "What the capture shows, one short line of 140 characters at most",
        ),
    ])
}

fn cluster() -> Schema {
    Schema::Object(vec![
        required(
            "name",
            Schema::String,
            "A short name for the unit of intent, such as Card vault, 60 characters at most",
        ),
        required(
            "changes",
            texts(1, CHANGES),
            "Two or three short lines on what changes, each one line of 140 characters at most",
        ),
        required(
            "files",
            texts(1, FILES),
            "The changed files that belong to it, as git diff names them, with the repository's folder in the workspace first when it has one, such as api/src/a.ts",
        ),
        optional(
            "flows",
            Schema::List(Box::new(flow()), 0, FLOWS),
            "The user flows it affects",
        ),
        optional(
            "touches",
            Schema::List(Box::new(touch()), 0, TOUCHES),
            "The steps of its flows that it changes, so the reviewer sees them highlighted",
        ),
        optional(
            "captures",
            Schema::List(Box::new(capture()), 0, CAPTURES),
            "Before and after screenshots or recordings you took of an interface it changed; never invent one",
        ),
        optional(
            "uncaptured",
            Schema::String,
            "Only when it changed an interface and the browser tools failed or are not offered: the error they gave, cut short to fit one line of 140 characters at most that the reviewer reads; never that there is no browser without having tried",
        ),
    ])
}

impl Tool for ReviewMap {
    fn name(&self) -> &'static str {
        "ReviewMap"
    }

    fn description(&self) -> &'static str {
        "When the work of a task is ready for review, record how a person should review it: the changes as an ordered list of clusters, each a unit of intent with a short name, two or three short lines on what changes, the changed files that belong to it (every changed file in exactly one cluster), the user flows it affects with the steps it changes and, when it changed an interface, the before and after screenshots you took with the browser tools, or recordings made with what the project has when the change is motion or a sequence of steps; open what you serve on localhost in the server's own browser (select_browser with deviceId server, when list_connected_browsers offers it), and only when that failed say why in uncaptured, with the error it gave. Name the cluster to start with in start. The board checks the files against the task's changes when the turn ends, puts any file you left out in a last cluster of its own and shows the map to whoever reviews the task; calling it again replaces the map. Everything is shown as plain text."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "clusters",
                Schema::List(Box::new(cluster()), 1, CLUSTERS),
                "The clusters, in the order to review them",
            ),
            optional(
                "start",
                Schema::String,
                "The name of the cluster to start with; the first when left out",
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
        let counted = checked(input)?;
        for picture in &counted.pictures {
            if !ctx.files.exists(&resolve(ctx.root, picture)) {
                return Err(format!(
                    "{picture} does not exist; take the screenshot with the browser tools or record it and keep it in the workspace, or leave that capture out"
                ));
            }
        }
        Ok(format!(
            "Recorded the review map: {} clusters, {} files, {} captures. The board checks the files against the task's changes when this turn ends and shows the map to whoever reviews the task.",
            counted.clusters,
            counted.files,
            counted.pictures.len()
        ))
    }
}

mod checked;
pub mod evidence;

#[cfg(test)]
mod tests;
