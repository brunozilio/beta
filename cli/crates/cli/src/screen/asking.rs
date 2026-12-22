use super::views::View;
use super::{DIALOG_CHROME, DIALOG_EDGES, DIALOG_MIN_ROWS, GRACE, Screen, Ui, lock};
use crate::print::talk;
use builtin::tools::review::Verdict;
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Question};
use std::io::Write;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use ui::diffview;
use ui::safe;
use ui::terminal::{Field, Filled, Reviewed, Step, Terminal, Watched};
use ui::theme;
use words::tr;

const WARNING_ROWS: usize = 2;
const LOOK: Duration = Duration::from_millis(50);

type Asked<'a, W, R> =
    &'a (dyn Fn(&mut Terminal<W>, &mut dyn FnMut() -> bool) -> Result<R, String> + Sync);

struct ByEvent<'a, R> {
    event: &'a dyn Fn(u64) -> Value,
    read: &'a dyn Fn(&Value) -> Option<R>,
}

type Won<R> = Option<(Option<u64>, Result<R, String>)>;

impl<W: Write + Send + 'static> Screen<W> {
    pub(super) fn approval(&self, request: &Request) -> Result<Answer, String> {
        let tool = &safe::text(request.tool);
        let args = &safe::value(request.args);
        let preview = request.preview.map(safe::text);
        let scope = match request.reason {
            Some(_) => None,
            None => builtin::modes::scope(request.tool, request.args),
        };
        let always = scope.map(|scope| tr!("Always allow {} in this session", safe::text(&scope)));
        let choices = match always.as_deref() {
            Some(always) => vec![tr!("Yes"), always, tr!("No")],
            None => vec![tr!("Yes"), tr!("No")],
        };
        let asked = |term: &mut Terminal<W>, changed: &mut dyn FnMut() -> bool| {
            let (title, mut body, (mut lines, mut height)) = match preview.as_deref() {
                Some(diff) => diff_prompt(term, diff, choices.len()),
                None => call_prompt(term, tool, args, choices.len()),
            };
            if let Some(reason) = request.reason {
                let said = term.theme().red(&safe::text(&words::translate(reason)));
                body.splice(0..0, [said, String::new()]);
                lines = lines.start + WARNING_ROWS..lines.end + WARNING_ROWS;
                height = height.saturating_sub(WARNING_ROWS).max(DIALOG_MIN_ROWS);
            }
            let body: Vec<&str> = body.iter().map(String::as_str).collect();
            term.approve(&title, &body, (lines, height), (&choices, GRACE), changed)
        };
        let offered = always.is_some();
        let by = ByEvent {
            event: &|id| talk::permission(id, request),
            read: &|reply| {
                let flag = |name: &str| reply.get(name) == Some(&Value::Bool(true));
                Some(match (flag("allow"), flag("always")) {
                    (true, true) if offered => Watched::Picked(1),
                    (true, _) => Watched::Picked(0),
                    (false, _) => Watched::Closed,
                })
            },
        };
        let Some((who, picked)) = self.race(&asked, &by) else {
            return Ok(Answer::No);
        };
        let (answer, always) = match picked? {
            Watched::Picked(0) => (Answer::Yes, false),
            Watched::Picked(1) if always.is_some() => (Answer::Yes, true),
            _ => (Answer::No, false),
        };
        if always {
            if let Some(trail) = self.trail() {
                trail.always(request.tool);
            }
            self.remember(request)?;
        }
        if !self.here(who) && self.attached() {
            self.brief(match (answer, always) {
                (Answer::Yes, true) => tr!("Always allowed on the phone."),
                (Answer::Yes, false) => tr!("Allowed on the phone."),
                (Answer::No, _) => tr!("Denied on the phone."),
            })?;
        }
        Ok(answer)
    }

    pub(super) fn question(
        &self,
        questions: &[Question],
    ) -> Result<Option<Vec<Vec<String>>>, String> {
        let steps: Vec<Step> = questions.iter().map(step).collect();
        let asked = |term: &mut Terminal<W>, changed: &mut dyn FnMut() -> bool| {
            term.question(steps.clone(), tr!("Submit"), GRACE, changed)
        };
        let by = ByEvent {
            event: &|id| talk::questions_of(id, questions),
            read: &|reply| Some(talk::picks(reply).map_or(Filled::Left, Filled::Done)),
        };
        let Some((_, filled)) = self.race(&asked, &by) else {
            return Ok(None);
        };
        Ok(match filled? {
            Filled::Done(answers) => Some(answers),
            Filled::Back | Filled::Left => None,
        })
    }

    pub(super) fn reviewed(&self, pages: &[(String, String)]) -> Result<Verdict, String> {
        let choices = [
            tr!("Yes, and switch to bypass permissions for this session"),
            tr!("Yes, manually approve edits"),
        ];
        let tell = tr!("Tell the agent what to change");
        let asked = |term: &mut Terminal<W>, changed: &mut dyn FnMut() -> bool| {
            term.review(pages, &choices, (tell, GRACE), changed)
        };
        let by = ByEvent {
            event: &|id| talk::review_of(id, pages),
            read: &|reply| {
                Some(match talk::verdict(reply) {
                    Verdict::Bypass => Reviewed::Picked(0),
                    Verdict::Manual | Verdict::Edited(_) => Reviewed::Picked(1),
                    Verdict::Change(change) => Reviewed::Told(change),
                    Verdict::Dismissed => Reviewed::Closed,
                })
            },
        };
        let Some((_, reviewed)) = self.race(&asked, &by) else {
            return Ok(Verdict::Dismissed);
        };
        let verdict = match reviewed? {
            Reviewed::Picked(0) => Verdict::Bypass,
            Reviewed::Picked(_) => Verdict::Manual,
            Reviewed::Told(change) => Verdict::Change(change),
            Reviewed::Closed => Verdict::Dismissed,
        };
        match verdict {
            Verdict::Bypass => self.switch_to("bypass")?,
            Verdict::Manual | Verdict::Edited(_) => self.switch_to("default")?,
            Verdict::Change(_) | Verdict::Dismissed => {}
        }
        Ok(verdict)
    }

    pub(super) fn switch_to(&self, name: &str) -> Result<(), String> {
        let at = {
            let stage = lock(&self.mirrors.stage);
            stage
                .settings
                .modes
                .iter()
                .position(|(each, _)| each == name)
        };
        at.map_or(Ok(()), |at| self.moved(at))
    }

    pub(super) fn answerable(&self) -> bool {
        let seen = |(_, ui, _): View<W>| lock(&ui).interactive();
        let watched = self.remote.headless() && !self.remote.ended();
        watched || self.mirrors.followers.any() || self.views().into_iter().any(seen)
    }

    fn race<R: Send>(&self, asked: Asked<W, R>, by: &ByEvent<R>) -> Won<R> {
        let number = self.mirrors.followers.ask(by.event);
        let fired = AtomicBool::new(false);
        let won: Mutex<Won<R>> = Mutex::new(None);
        let headless = self.remote.headless();
        self.remote.waiting(true);
        thread::scope(|scope| {
            let mut seen: Vec<Ui<W>> = Vec::new();
            while !fired.load(Ordering::SeqCst) {
                for view in self.newcomers(&mut seen) {
                    let (fired, won) = (&fired, &won);
                    scope.spawn(move || self.answer(view, asked, fired, won));
                }
                if (seen.is_empty() && !headless && !self.mirrors.followers.any())
                    || (headless && self.remote.ended())
                {
                    fired.store(true, Ordering::SeqCst);
                }
                let reply = self.mirrors.followers.reply(number);
                if let Some((phone, given)) =
                    reply.and_then(|(phone, reply)| Some((phone, (by.read)(&reply)?)))
                    && !fired.swap(true, Ordering::SeqCst)
                {
                    self.acting(Some(phone));
                    *lock(&won) = Some((None, Ok(given)));
                }
                thread::sleep(LOOK);
            }
        });
        self.mirrors.followers.answered(number);
        self.remote.waiting(false);
        won.into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn answer<R>(
        &self,
        view: View<W>,
        asked: Asked<W, R>,
        fired: &AtomicBool,
        won: &Mutex<Won<R>>,
    ) {
        let (who, ui, gone) = view;
        let answer = asked(&mut lock(&ui), &mut || fired.load(Ordering::SeqCst));
        if !gone.load(Ordering::SeqCst) && !fired.swap(true, Ordering::SeqCst) {
            self.acting(who);
            *lock(won) = Some((who, answer));
        }
    }

    fn newcomers(&self, seen: &mut Vec<Ui<W>>) -> Vec<View<W>> {
        let fresh: Vec<View<W>> = self
            .views()
            .into_iter()
            .filter(|(_, ui, _)| !seen.iter().any(|each| Arc::ptr_eq(each, ui)))
            .filter(|(_, ui, _)| lock(ui).interactive())
            .collect();
        seen.extend(fresh.iter().map(|(_, ui, _)| Arc::clone(ui)));
        fresh
    }
}

fn step(question: &Question) -> Step {
    Step {
        header: safe::text(question.header),
        title: safe::text(question.text),
        choices: question.choices.iter().map(safe_choice).collect(),
        field: match question.choices.is_empty() {
            true => Field::Text,
            false => Field::Open {
                multi: question.multi,
            },
        },
        needs: None,
        optional: false,
    }
}

fn safe_choice((label, hint): &(String, String)) -> (String, String) {
    (safe::text(label), safe::text(hint))
}

type Region = (Range<usize>, usize);

fn call_prompt<W: Write>(
    term: &Terminal<W>,
    tool: &str,
    args: &json::Value,
    choices: usize,
) -> (String, Vec<String>, Region) {
    let columns = term.columns().saturating_sub(DIALOG_EDGES);
    let fields = theme::call_whole(term.theme(), tool, args, columns);
    let body: Vec<String> = fields.into_iter().skip(1).collect();
    let room = term.rows().saturating_sub(DIALOG_CHROME + choices);
    let region = (0..body.len(), room.max(DIALOG_MIN_ROWS));
    (tr!("Allow the {} tool call?", tool), body, region)
}

fn diff_prompt<W: Write>(
    term: &Terminal<W>,
    diff: &str,
    choices: usize,
) -> (String, Vec<String>, Region) {
    let theme = term.theme();
    let view = diffview::render(theme, diff, term.columns().saturating_sub(DIALOG_EDGES));
    let room = term.rows().saturating_sub(DIALOG_CHROME + choices);
    let mut body = view.rows.clone();
    let region = (0..body.len(), room.max(DIALOG_MIN_ROWS));
    body.push(String::new());
    body.push(view.question());
    let title = if view.created {
        tr!("Create file")
    } else {
        tr!("Edit file")
    };
    (title.to_string(), body, region)
}

#[cfg(test)]
mod tests;
