mod copying;
mod describing;
mod patching;
mod showing;
#[cfg(test)]
mod testing;
mod tries;
mod turns;

use crate::print::front::{object, text};
use builtin::modes::Current;
use builtin::tools::draw_screen::{picked, settles};
use describing::{ABOUT, schema};
use encoding::sha256::sha256_hex;
use json::Value;
use json::schema::Schema;
use local::sandbox::Sandbox;
use sdk::{Tool, ToolCtx};
use showing::{Asked, Stage, Taken, asked};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;
use toolbox::drawing::{Decision, Idea, OPTIONS};
use toolbox::prototype::{CHANGES, Choice, Shown, TOOL};
use tries::{GIVE_UP, Tries};

const PLAN: &str = "plan";
const HEX: usize = 8;
const OVER: &str = "a prototype is made only while planning; the plan was approved, so build it";
const OFFLINE: &str = "commands have no network here, so the project cannot be installed";
const BUILD: &str = "Write the plan for this screen: name each pick in it, and say that the screen is built as the prototype shows it, with the picked options alone and the real data. A later message of the person such as `Name: Option` changes that pick.";
const REDRAW: &str = "Answer what they ask with the prototype: change the copy and call show again, each decision already picked with all its options and the pick in picked, and the others with new options. If they ask for something that is no screen, do that instead.";

type Telling = Box<dyn Fn(Value) + Send + Sync>;

pub struct Prototype {
    draft: Sandbox,
    home: PathBuf,
    mode: Current,
    tries: Mutex<Tries>,
    tell: Telling,
}

struct Place {
    root: PathBuf,
    tree: PathBuf,
    copy: PathBuf,
    switch: String,
}

fn switch() -> String {
    let task = std::env::var(toolbox::tasks::variable()).unwrap_or_default();
    let hash = sha256_hex(task.as_bytes());
    format!("prototype_{}", hash.get(..HEX).unwrap_or(&hash))
}

fn decided(choices: &[Choice]) -> Vec<Decision> {
    let idea = |name: &String| Idea {
        name: name.clone(),
        html: String::new(),
    };
    let each = |choice: &Choice| {
        let names = choice.options.iter().map(|way| &way.name);
        let most = if choice.picked { 1 } else { OPTIONS };
        Decision {
            name: choice.name.clone(),
            options: names.take(most).map(idea).collect(),
        }
    };
    choices.iter().map(each).collect()
}

fn left(root: &Path, taken: &Taken) -> Result<Vec<String>, String> {
    let folder = toolbox::tasks::shown(root);
    let _ = fs::remove_dir_all(&folder);
    let failed = |error| format!("cannot keep the pictures: {error}");
    fs::create_dir(&folder).map_err(failed)?;
    if !toolbox::worktree::plain(&folder) {
        return Err("cannot keep the pictures: .agents is a link; remove it".to_string());
    }
    let mut names = Vec::new();
    for (at, shot) in taken.shots.iter().enumerate() {
        let name = format!("{at}.png");
        fs::write(folder.join(&name), shot).map_err(failed)?;
        names.push(name);
    }
    fs::write(folder.join(CHANGES), &taken.patch).map_err(failed)?;
    Ok(names)
}

impl Prototype {
    fn place(&self, ctx: &ToolCtx, args: &Value) -> Result<Place, String> {
        let root = PathBuf::from(ctx.real_root());
        let trees = toolbox::tasks::repositories(&self.home, &root);
        let trees: Vec<PathBuf> = trees.into_iter().map(PathBuf::from).collect();
        let name = |tree: &PathBuf| {
            let name = tree.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let given = args.get("repository").and_then(Value::as_str).unwrap_or("");
        let given = given.trim().trim_matches('/');
        let found = match trees.as_slice() {
            [only] if given.is_empty() => Some(only),
            _ => trees.iter().find(|tree| name(tree) == given),
        };
        let found = found.ok_or_else(|| {
            let all: Vec<String> = trees.iter().map(name).collect();
            format!(
                "repository names the one with the screen: {}",
                all.join(", ")
            )
        })?;
        Ok(Place {
            copy: toolbox::tasks::prototype(&root).join(name(found)),
            tree: found.clone(),
            switch: switch(),
            root,
        })
    }

    fn prepares(&self, place: &Place) -> Result<String, String> {
        let kept = place.copy.is_dir();
        if !kept {
            copying::copied(&place.tree, &place.copy)?;
        }
        let (copy, switch) = (place.copy.display(), &place.switch);
        let stands = if kept {
            "The copy made before is still in"
        } else {
            "The project is copied in"
        };
        Ok(format!(
            "{stands} {copy}. Write every option there with Write and Edit, with the project's own components, styles and routes; the task's own files stay as they are.\n\nThe address picks the options: `?{switch}=List:0,Filter:1` shows the first option of List and the second of Filter, by the names and the order you pass to show. Read it in the screen with `new URLSearchParams(location.search).get(\"{switch}\")`, and show the first of each when it is missing.\n\nNo real service answers there: answer the API with realistic data in the person's language, in new files alone, all in one folder named `{switch}`, and sign in by the mock when the screen asks for it. Install nothing yourself: show runs the commands."
        ))
    }

    fn taken(&self, ctx: &ToolCtx, (place, asked): (&Place, &Asked)) -> Result<Taken, String> {
        let cancelled = || ctx.front.cancelled();
        let apart = self.draft.elsewhere().is_some();
        let _turn = match apart {
            true => None,
            false => {
                let turn = turns::taken(&self.home, &cancelled);
                Some(turn.map_err(|why| format!("{why}\n\n{GIVE_UP}"))?)
            }
        };
        if !apart {
            local::capture::room().map_err(|why| format!("{why}\n\n{GIVE_UP}"))?;
        }
        let mut tries = self.tries.lock().unwrap_or_else(PoisonError::into_inner);
        let since = Instant::now();
        let stage = Stage {
            shell: ctx.shell,
            draft: &self.draft,
            cancelled: &cancelled,
            tree: &place.tree,
            copy: &place.copy,
            switch: &place.switch,
            until: since + tries.left().ok_or(GIVE_UP)?,
        };
        let taken = stage.taken(asked);
        self.draft.rest();
        match taken {
            Ok(taken) => {
                tries.shown();
                Ok(taken)
            }
            Err(_) if cancelled() => Err("cancelled".to_string()),
            Err(why) => Err(tries.failed(&why, since.elapsed())),
        }
    }

    fn shows(&self, ctx: &ToolCtx, (place, args): (&Place, &Value)) -> Result<String, String> {
        if !place.copy.is_dir() {
            return Err("there is no copy yet; call prepare first".to_string());
        }
        let asked = asked(args)?;
        let decisions = decided(&asked.decisions);
        settles(ctx.front, &decisions)?;
        let taken = self.taken(ctx, (place, &asked))?;
        let name = place.tree.file_name().unwrap_or_default();
        let shown = Shown {
            repository: name.to_string_lossy().into_owned(),
            switch: place.switch.clone(),
            width: asked.size.0,
            height: asked.size.1,
            decisions: asked.decisions,
            shots: left(&place.root, &taken)?,
            patch: CHANGES.to_string(),
        };
        (self.tell)(object(vec![
            ("type", text("prototype")),
            ("shown", shown.value()),
        ]));
        picked((ctx.front, TOOL), &decisions, (BUILD, REDRAW))
    }
}

impl Tool for Prototype {
    fn name(&self) -> &'static str {
        TOOL
    }

    fn description(&self) -> &'static str {
        ABOUT
    }

    fn schema(&self) -> Schema {
        schema()
    }

    fn read_only(&self) -> bool {
        true
    }

    fn one_at_a_time(&self) -> bool {
        true
    }

    fn main_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        if self.mode.name() != PLAN {
            return Err(OVER.to_string());
        }
        if self.draft.offline() {
            return Err(format!("{OFFLINE}\n\n{GIVE_UP}"));
        }
        let place = self.place(ctx, args)?;
        match args.get("action").and_then(Value::as_str) {
            Some("prepare") => self.prepares(&place),
            _ => self.shows(ctx, (&place, args)),
        }
    }
}

pub fn offer(draft: Option<Sandbox>, home: &str, mode: &Current) -> Option<Box<dyn Tool>> {
    Some(Box::new(Prototype {
        draft: draft?,
        home: PathBuf::from(home),
        mode: mode.clone(),
        tries: Mutex::default(),
        tell: Box::new(crate::print::line),
    }))
}

#[cfg(test)]
mod tests;
