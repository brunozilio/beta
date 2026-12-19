use super::{DIALOG_EDGES, Screen, Ui, lock};
use crate::app::by_hand::unopened;
use sdk::ports::{Browser, Callback};
use std::io::Write;
use std::thread::{self, ScopedJoinHandle};
use ui::terminal::{Field, Filled, Step, Watched};
use ui::theme::{self, Theme};
use words::tr;

#[derive(Clone, PartialEq, Eq)]
pub struct Offer {
    url: String,
    code: Option<String>,
    opened: bool,
}

impl Offer {
    fn returns_here(&self) -> bool {
        ["localhost", "127.0.0.1"]
            .iter()
            .any(|host| self.url.contains(&format!("=http%3A%2F%2F{host}%3A")))
    }
}

pub struct Announced<'a, W: Write> {
    pub real: &'a dyn Browser,
    pub screen: &'a Screen<W>,
}

impl<W: Write + Send + 'static> Browser for Announced<'_, W> {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String> {
        let mut offer = Offer {
            url: url.to_string(),
            code: code.map(str::to_string),
            opened: true,
        };
        if self.screen.offer(&offer) {
            offer.opened = self.real.open(url, None).is_ok();
            self.screen.offer(&offer);
            return Ok(());
        }
        if lock(&self.screen.private()).interactive() {
            return self.real.open(url, None);
        }
        let heading = match self.real.open(url, None) {
            Ok(()) => opening(),
            Err(_) => unopened(),
        };
        let link = lock(&self.screen.private()).theme().link(url);
        let code = code
            .map(|code| format!("\n{}", tr!("Enter this code there: {}", code)))
            .unwrap_or_default();
        self.screen
            .notice_for_now(&format!("{heading}\n{link}{code}"))
    }
}

impl<W: Write + Send + 'static> Screen<W> {
    fn offer(&self, offer: &Offer) -> bool {
        let mut signing = lock(&self.signing);
        match signing.as_mut() {
            Some(slot) => {
                *slot = Some(offer.clone());
                true
            }
            None => false,
        }
    }

    fn offered(&self) -> Option<Offer> {
        lock(&self.signing).clone().flatten()
    }

    fn waiting(&self, on: bool) {
        *lock(&self.signing) = on.then_some(None);
    }
}

pub struct Signing<'a, W: Write> {
    pub ui: &'a Ui<W>,
    pub screen: &'a Screen<W>,
    pub callback: &'a dyn Callback,
    pub interactive: bool,
}

pub fn signing<W: Write + Send + 'static, T: Send>(
    on: &Signing<W>,
    title: &str,
    work: impl FnOnce() -> Result<T, String> + Send,
) -> Result<Option<T>, String> {
    if !on.interactive {
        return work().map(Some);
    }
    on.callback.cancel(false);
    on.screen.waiting(true);
    let (cancelled, done) = thread::scope(|scope| {
        let job = scope.spawn(work);
        let cancelled = watched(on, title, &job);
        if cancelled != Ok(false) {
            on.callback.cancel(true);
        }
        let done = job
            .join()
            .map_err(|_| tr!("the sign-in stopped unexpectedly; try again").to_string());
        (cancelled, done)
    });
    on.screen.waiting(false);
    on.callback.cancel(false);
    match (cancelled?, done?) {
        (true, _) => Ok(None),
        (false, result) => result.map(Some),
    }
}

fn watched<W: Write + Send + 'static, T>(
    on: &Signing<W>,
    title: &str,
    job: &ScopedJoinHandle<'_, Result<T, String>>,
) -> Result<bool, String> {
    let mut said: Option<String> = None;
    loop {
        if job.is_finished() {
            return Ok(false);
        }
        let offer = on.screen.offered();
        let (theme, columns) = {
            let term = lock(on.ui);
            (*term.theme(), term.columns())
        };
        let mut body = described(&theme, offer.as_ref(), columns.saturating_sub(DIALOG_EDGES));
        body.extend(said.iter().map(|said| theme.dim(said)));
        let (copy, paste, cancel) = (tr!("Copy link"), tr!("Paste the address"), tr!("Cancel"));
        let returns = offer.as_ref().is_some_and(Offer::returns_here);
        let choices: &[&str] = match (&offer, returns) {
            (Some(_), true) => &[copy, paste, cancel],
            (Some(_), false) => &[copy, cancel],
            (None, _) => &[cancel],
        };
        let body: Vec<&str> = body.iter().map(String::as_str).collect();
        let mut changed = || job.is_finished() || on.screen.offered() != offer;
        let answer = lock(on.ui).watch(title, &body, choices, &mut changed)?;
        match (answer, &offer) {
            (Watched::Changed, _) => {}
            (Watched::Picked(0), Some(offer)) => {
                lock(on.ui).copy(&offer.url);
                said = Some(tr!("Copied the link.").to_string());
            }
            (Watched::Picked(1), Some(_)) if returns => {
                said = pasted(on, &mut || job.is_finished())?;
            }
            (Watched::Picked(_) | Watched::Closed, _) => return Ok(true),
        }
    }
}

fn pasted<W: Write + Send + 'static>(
    on: &Signing<W>,
    finished: &mut dyn FnMut() -> bool,
) -> Result<Option<String>, String> {
    let step = Step {
        header: String::new(),
        title: tr!("Address the browser ended on").to_string(),
        choices: Vec::new(),
        field: Field::Text,
        needs: None,
        optional: false,
    };
    let filled = lock(on.ui).form(vec![step], "", false, finished)?;
    let Filled::Done(answers) = filled else {
        return Ok(None);
    };
    Ok(Some(match on.callback.pasted(&answers.concat().concat()) {
        Ok(()) => tr!("Finishing the sign-in…").to_string(),
        Err(problem) => words::translate(&problem),
    }))
}

fn described(theme: &Theme, offer: Option<&Offer>, room: usize) -> Vec<String> {
    let Some(offer) = offer else {
        return vec![String::new(), theme.dim(tr!("Starting the sign-in…"))];
    };
    let heading = if offer.opened { opening() } else { unopened() };
    let mut lines = vec![String::new(), heading.to_string()];
    lines.extend(theme::fold(&theme.link(&offer.url), room));
    if let Some(code) = &offer.code {
        lines.push(tr!("Enter this code there: {}", theme.bold(code)));
    }
    if !offer.opened && offer.returns_here() {
        lines.push(
            tr!("If the browser ends on a page that does not load, copy its address and paste it here.")
                .to_string(),
        );
    }
    lines.push(String::new());
    lines.push(theme.dim(tr!("This waits until you finish in the browser.")));
    lines
}

fn opening() -> &'static str {
    tr!("Opening the browser to sign in:")
}

#[cfg(test)]
mod tests;
