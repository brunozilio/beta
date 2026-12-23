use super::{about, history, place, task};
use crate::card::Card;
use crate::making::made;
use crate::projects::Project;
use toolbox::pieces::{DOCUMENT, FOLDER, IMAGE, VIDEO};

pub const SWITCH: &str = "When what the person wants in hand at the end is a finished image, video or document and not a change in the application, plan nothing: call TaskResult with that kind and no files, and end the turn.";
const RULE: &str = "Deliver the thing itself, finished: never code, an outline or an explanation of it in its place. Real words in the language of the person, no placeholder and no filler. Never state as fact a price, a date, an address or a claim about the company that nobody gave you: leave it out or, when the piece cannot do without it, ask once with AskUserQuestion. When the project has a brand (its logo, colours, typefaces, tone), find it in the repositories and follow it. The repositories are only for reading: change nothing in them and commit nothing.";
const LOADS: &str = "Each file stands alone: no script and nothing loaded from another file or address; a picture or a typeface goes inside it as a data: address. For text, name a typeface you embedded or a generic family.";
const PICTURE: &str = "Each version is one well-formed SVG with xmlns and a viewBox of the published size: 1080 by 1350 for a post, 1080 by 1080 when a square is asked for, 1080 by 1920 for a story. For a post make three versions that differ in the idea and not only in the colour, unless another number is asked for; a carousel is one file per slide. Compose it as a designer would: one focal point, large short text inside the margins, broken by hand with tspan so nothing runs out, strong contrast, drawn shapes with depth rather than loose icons. Give the text to publish with it, hashtags included, as the caption.";
const FILM: &str = "Each scene is one well-formed SVG with xmlns and a viewBox of the published size, 1080 by 1920 unless another shape is asked for, moved only by CSS keyframes in its own style element, with no animate or set element. A scene starts at zero, plays once, holds its last frame (animation-fill-mode both) and lasts the whole seconds you give it; the scenes play one after the other. Without a length asked for, make 15 seconds in three scenes. Text stays readable for as long as it takes to read. There is no sound.";
const PAPER: &str = "Give one HTML file with its own style element, or Markdown when plain text is enough. The board lays it out on A4 pages with margins of its own: set no page size, fixed height or fixed position, use headings, short paragraphs, lists and tables, start a part on a new page with break-before: page and keep a figure whole with break-inside: avoid. Draw charts as inline SVG.";
const HAND: &str = "Before you deliver it with TaskResult, look at what you made as the person will see it: where a command here turns it into a picture (rsvg-convert, convert), write that picture in /tmp and Read it, then fix what is cut, crowded or misaligned. End with one short sentence on what you delivered, with no list of files and no path.";
const CHANGED: &str = "Deliver what the person asks for as new files in the same folder, with new names, never over one already delivered, and call TaskResult with every file of the new version, the ones that did not change included. When they now want a change in the application instead, call TaskResult with kind code and no files, and end the turn.";

fn way(kind: &str) -> &'static str {
    match kind {
        IMAGE => PICTURE,
        VIDEO => FILM,
        DOCUMENT => PAPER,
        _ => "",
    }
}

fn make(card: &Card) -> String {
    let kind = made(card).unwrap_or("");
    let folder = format!("{}/{FOLDER}", card.text("worktree"));
    format!(
        "This task asks for a finished {kind}. {RULE}\n\nWrite the files in `{folder}/`, outside every repository. {LOADS} {}\n\n{HAND} {CHANGED}",
        way(kind)
    )
}

pub fn creating(card: &Card, said: &str, project: Option<&Project>) -> String {
    let mut parts = vec![
        task(card).trim_end().to_string(),
        about(project),
        place(project),
        make(card),
    ];
    let before = history(card, false);
    if !before.is_empty() {
        parts.push(format!("Conversation so far:\n{before}"));
    }
    if !said.is_empty() {
        parts.push(format!("The person now says:\n{said}"));
    }
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}
