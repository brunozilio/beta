mod copying;
mod describing;
mod handing;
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
use handing::Handed;
use json::Value;
use json::schema::Schema;
use local::sandbox::Sandbox;
use patching::Kept;
use sdk::{Tool, ToolCtx};
use showing::{Asked, Stage, Taken, asked};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use toolbox::drawing::{Decision, Idea, OPTIONS};
use toolbox::prototype::{CHANGES, Choice, Shown, TOOL};
use toolbox::tasks::BOARD;
use tries::{GIVE_UP, Tries};

const PLAN: &str = "plan";
const HEX: usize = 8;
const OVER: &str = "a prototype is made only while planning; the plan was approved, so build it";
const OFFLINE: &str = "commands have no network here, so the project cannot be installed";
const TAKEN: &str = "already holds files that no prototype made, and they stay as they are";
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
    tree: PathBuf,
    own: Kept,
    shown: PathBuf,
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
        let home = self.home.canonicalize();
        let board = home.unwrap_or_else(|_| self.home.clone()).join(BOARD);
        let own = toolbox::tasks::copies(&board, &root);
        Ok(Place {
            own: Kept::at(own.join(name(found))),
            shown: toolbox::tasks::shown(&board, &root),
            copy: toolbox::tasks::prototype(&root).join(name(found)),
            tree: found.clone(),
            switch: switch(),
        })
    }

    fn prepares(&self, place: &Place) -> Result<String, String> {
        let kept = place.own.stands(&place.copy);
        if !kept {
            if place.own.foreign(&place.copy) {
                return Err(format!("{} {TAKEN}\n\n{GIVE_UP}", place.copy.display()));
            }
            place.own.begins(&place.tree, &place.copy)?;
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
        let left = self.tries().left().ok_or(GIVE_UP)?;
        let since = Instant::now();
        let stage = Stage {
            shell: ctx.shell,
            draft: &self.draft,
            cancelled: &cancelled,
            own: &place.own,
            copy: &place.copy,
            switch: &place.switch,
            until: since + left,
        };
        let taken = stage.taken(asked);
        self.draft.rest();
        self.counted(ctx, taken, since.elapsed())
    }

    fn tries(&self) -> MutexGuard<'_, Tries> {
        self.tries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn counted<T>(
        &self,
        ctx: &ToolCtx,
        done: Result<T, String>,
        took: Duration,
    ) -> Result<T, String> {
        match done {
            Err(_) if ctx.front.cancelled() => Err("cancelled".to_string()),
            done => done.map_err(|why| self.tries().failed(&why, took)),
        }
    }

    fn handed(
        &self,
        ctx: &ToolCtx,
        (place, asked): (&Place, &Asked),
        taken: &Taken,
    ) -> Result<(), String> {
        let (handed, shots) = Handed::left(place.shown.clone(), taken)?;
        let name = place.tree.file_name().unwrap_or_default();
        let shown = Shown {
            repository: name.to_string_lossy().into_owned(),
            switch: place.switch.clone(),
            width: asked.size.0,
            height: asked.size.1,
            decisions: asked.decisions.clone(),
            shots,
            patch: CHANGES.to_string(),
        };
        (self.tell)(object(vec![
            ("type", text("prototype")),
            ("shown", shown.value()),
        ]));
        handed.taken(&|| ctx.front.cancelled())
    }

    fn shows(&self, ctx: &ToolCtx, (place, args): (&Place, &Value)) -> Result<String, String> {
        if !place.own.stands(&place.copy) {
            return Err("there is no copy yet; call prepare first".to_string());
        }
        let asked = asked(args)?;
        let decisions = decided(&asked.decisions);
        settles(ctx.front, &decisions)?;
        let taken = self.taken(ctx, (place, &asked))?;
        let since = Instant::now();
        let handed = self.handed(ctx, (place, &asked), &taken);
        self.counted(ctx, handed, since.elapsed())?;
        self.tries().shown();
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
