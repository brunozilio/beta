use super::views::View;
use super::{DIALOG_CHROME, DIALOG_EDGES, DIALOG_MIN_ROWS, Screen, Ui, lock};
use sdk::front::Request;
use sdk::{Answer, Question, Verdict};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use sys::tr;
use ui::diffview;
use ui::terminal::{Field, Filled, Reviewed, Step, Terminal, Watched};
use ui::theme;

const LOOK: Duration = Duration::from_millis(50);

type Asked<'a, W, R> =
    &'a (dyn Fn(&mut Terminal<W>, &mut dyn FnMut() -> bool) -> Result<R, String> + Sync);

type Won<R> = Option<(Option<u64>, Result<R, String>)>;

impl<W: Write + Send + 'static> Screen<W> {
    pub(super) fn approval(&self, request: &Request) -> Result<Answer, String> {
        let always = tr!("Always allow {} in this session", request.tool);
        let choices = match request.warning {
            Some(_) => vec![tr!("Yes"), tr!("No")],
            None => vec![tr!("Yes"), always.as_str(), tr!("No")],
        };
        let asked = |term: &mut Terminal<W>, changed: &mut dyn FnMut() -> bool| {
            let (title, mut body) = match request.preview {
                Some(diff) => diff_prompt(term, diff, choices.len()),
                None => {
                    let columns = term.columns().saturating_sub(DIALOG_EDGES);
                    let fields =
                        theme::call_fields(term.theme(), request.tool, request.args, columns);
                    let title = tr!("Allow the {} tool call?", request.tool);
                    (title, fields.into_iter().skip(1).collect())
                }
            };
            if let Some(warning) = request.warning {
                let said = term.theme().red(&sys::words::translate(warning));
                body.splice(0..0, [said, String::new()]);
            }
            let body: Vec<&str> = body.iter().map(String::as_str).collect();
            term.watch(&title, &body, &choices, changed)
        };
        let Some((who, picked)) = self.race(&asked) else {
            return Ok(Answer::No);
        };
        let answer = match picked? {
            Watched::Picked(0) => Answer::Yes,
            Watched::Picked(1) if request.warning.is_none() => Answer::Always,
            _ => Answer::No,
        };
        if who.is_some() && lock(&self.ui).interactive() {
            self.brief(match answer {
                Answer::Yes => tr!("Allowed on the phone."),
                Answer::Always => tr!("Always allowed on the phone."),
                Answer::No => tr!("Denied on the phone."),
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
            term.form(steps.clone(), tr!("Submit"), false, changed)
        };
        let Some((_, filled)) = self.race(&asked) else {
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
            term.review(pages, &choices, tell, changed)
        };
        let Some((_, reviewed)) = self.race(&asked) else {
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
            Verdict::Manual => self.switch_to("default")?,
            Verdict::Change(_) | Verdict::Dismissed => {}
        }
        Ok(verdict)
    }

    fn switch_to(&self, name: &str) -> Result<(), String> {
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

    fn race<R: Send>(&self, asked: Asked<W, R>) -> Won<R> {
        let fired = AtomicBool::new(false);
        let won: Mutex<Won<R>> = Mutex::new(None);
        let headless = self.remote.headless();
        self.remote.waiting(true);
        thread::scope(|scope| {
            let mut seen: Vec<Ui<W>> = Vec::new();
            while !fired.load(Ordering::SeqCst) {
                for view in self.newcomers(&mut seen) {
                    let (fired, won) = (&fired, &won);
                    scope.spawn(move || answer(view, asked, fired, won));
                }
                if (seen.is_empty() && !headless) || (headless && self.remote.ended()) {
                    fired.store(true, Ordering::SeqCst);
                }
                thread::sleep(LOOK);
            }
        });
        self.remote.waiting(false);
        won.into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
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

fn answer<W: Write, R>(view: View<W>, asked: Asked<W, R>, fired: &AtomicBool, won: &Mutex<Won<R>>) {
    let (who, ui, gone) = view;
    let answer = asked(&mut lock(&ui), &mut || fired.load(Ordering::SeqCst));
    if !gone.load(Ordering::SeqCst) && !fired.swap(true, Ordering::SeqCst) {
        *lock(won) = Some((who, answer));
    }
}

fn step(question: &Question) -> Step {
    Step {
        header: question.header.to_string(),
        title: question.text.to_string(),
        choices: question.choices.to_vec(),
        field: match question.choices.is_empty() {
            true => Field::Text,
            false => Field::Open {
                multi: question.multi,
            },
        },
        needs: None,
    }
}

fn diff_prompt<W: Write>(term: &Terminal<W>, diff: &str, choices: usize) -> (String, Vec<String>) {
    let theme = term.theme();
    let view = diffview::render(theme, diff, term.columns().saturating_sub(DIALOG_EDGES));
    let room = term.rows().saturating_sub(DIALOG_CHROME + choices);
    let mut body = view.capped(theme, room.max(DIALOG_MIN_ROWS), Vec::new(), "");
    body.push(String::new());
    body.push(view.question());
    let title = if view.created {
        tr!("Create file")
    } else {
        tr!("Edit file")
    };
    (title.to_string(), body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::Front;
    use std::sync::atomic::AtomicUsize;
    use std::sync::mpsc;
    use ui::keys::Key;

    fn asked(choices: &[(String, String)]) -> Step {
        step(&Question {
            header: "Name",
            text: "What name?",
            choices,
            multi: true,
        })
    }

    #[test]
    fn a_question_without_choices_becomes_a_text_field() {
        assert_eq!(asked(&[]).field, Field::Text);
    }

    #[test]
    fn a_question_with_choices_keeps_other_and_its_multi_flag() {
        let choices = [("Scrum".to_string(), String::new())];
        assert_eq!(asked(&choices).field, Field::Open { multi: true });
    }

    fn reviewing(keys: &[Key]) -> (Verdict, usize) {
        let (sender, receiver) = mpsc::channel();
        for key in keys {
            sender.send(key.clone()).unwrap();
        }
        let term = Terminal::mirror(Vec::new(), 80, 24, receiver);
        let screen = Screen::new(Arc::new(Mutex::new(term)));
        let names = ["default", "accept_edits", "plan", "bypass"];
        let modes = names.map(|name| (name.to_string(), String::new()));
        screen.modes(modes.to_vec()).unwrap();
        let mode = Arc::new(AtomicUsize::new(2));
        screen.follow(Arc::clone(&mode));
        let verdict = screen.review("# Plan\n1. step");
        (verdict, mode.load(Ordering::SeqCst))
    }

    #[test]
    fn an_approved_plan_leaves_plan_mode_for_the_mode_the_person_chose() {
        assert_eq!(reviewing(&[Key::Enter]), (Verdict::Bypass, 3));
        assert_eq!(reviewing(&[Key::Text("2".into())]), (Verdict::Manual, 0));
    }

    #[test]
    fn a_requested_change_or_a_closed_panel_keeps_plan_mode() {
        let typed = [
            Key::Text("3".into()),
            Key::Text("fewer steps".into()),
            Key::Enter,
        ];
        assert_eq!(
            reviewing(&typed),
            (Verdict::Change("fewer steps".to_string()), 2)
        );
        assert_eq!(reviewing(&[Key::Escape]), (Verdict::Dismissed, 2));
    }
}
