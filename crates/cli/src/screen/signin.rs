use super::{DIALOG_EDGES, Screen, Ui, lock};
use sdk::ports::{Browser, Callback};
use std::io::Write;
use std::thread::{self, ScopedJoinHandle};
use sys::tr;
use ui::terminal::Watched;
use ui::theme::{self, Theme};

#[derive(Clone, PartialEq, Eq)]
pub struct Offer {
    url: String,
    code: Option<String>,
}

pub struct Announced<'a, W: Write> {
    pub real: &'a dyn Browser,
    pub screen: &'a Screen<W>,
}

impl<W: Write + Send + 'static> Browser for Announced<'_, W> {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String> {
        let offer = Offer {
            url: url.to_string(),
            code: code.map(str::to_string),
        };
        if !self.screen.offer(&offer) {
            let link = lock(&self.screen.ui).theme().link(url);
            let code = code
                .map(|code| format!("\n{}", tr!("Enter this code there: {}", code)))
                .unwrap_or_default();
            self.screen
                .notice_for_now(&format!("{}\n{link}{code}", opening()))?;
        }
        self.real.open(url, None)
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
    let mut copied = false;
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
        if copied {
            body.push(theme.dim(tr!("Copied the link.")));
        }
        let (copy, cancel) = (tr!("Copy link"), tr!("Cancel"));
        let choices: &[&str] = match offer {
            Some(_) => &[copy, cancel],
            None => &[cancel],
        };
        let body: Vec<&str> = body.iter().map(String::as_str).collect();
        let mut changed = || job.is_finished() || on.screen.offered() != offer;
        let answer = lock(on.ui).watch(title, &body, choices, &mut changed)?;
        match (answer, &offer) {
            (Watched::Changed, _) => {}
            (Watched::Picked(0), Some(offer)) => {
                lock(on.ui).copy(&offer.url);
                copied = true;
            }
            (Watched::Picked(_) | Watched::Closed, _) => return Ok(true),
        }
    }
}

fn described(theme: &Theme, offer: Option<&Offer>, room: usize) -> Vec<String> {
    let Some(offer) = offer else {
        return vec![String::new(), theme.dim(tr!("Starting the sign-in…"))];
    };
    let mut lines = vec![String::new(), opening().to_string()];
    lines.extend(theme::fold(&theme.link(&offer.url), room));
    if let Some(code) = &offer.code {
        lines.push(tr!("Enter this code there: {}", theme.bold(code)));
    }
    lines.push(String::new());
    lines.push(theme.dim(tr!("This waits until you finish in the browser.")));
    lines
}

fn opening() -> &'static str {
    tr!("Opening the browser to sign in:")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::ports::{Arrival, Listening};
    use std::sync::{Arc, Mutex};
    use ui::terminal::Terminal;
    use ui::theme::Level;

    struct Opened(Mutex<Vec<String>>);

    impl Browser for Opened {
        fn open(&self, url: &str, _code: Option<&str>) -> Result<(), String> {
            lock(&self.0).push(url.to_string());
            Ok(())
        }
    }

    struct Untouched;

    impl Callback for Untouched {
        fn listen(&self, _port: u16, _path: &str) -> Result<Listening, String> {
            Err("unused".to_string())
        }
        fn next(&self, _at: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
            Err("unused".to_string())
        }
        fn code(&self, _answer: usize) -> Result<String, String> {
            Err("unused".to_string())
        }
        fn redirect(&self, _answer: usize, _to: &str) -> Result<(), String> {
            Err("unused".to_string())
        }
        fn finish(&self, _answer: usize, _error: Option<&str>) -> Result<(), String> {
            Err("unused".to_string())
        }
        fn cancel(&self, _cancelled: bool) {
            panic!("a sign-in without a screen has nothing to cancel");
        }
    }

    fn screen() -> Screen<Vec<u8>> {
        Screen::new(Arc::new(Mutex::new(Terminal::new(
            Vec::new(),
            Vec::new(),
            false,
        ))))
    }

    #[test]
    fn a_waiting_panel_takes_the_link_and_nothing_is_printed() {
        let screen = screen();
        let real = Opened(Mutex::new(Vec::new()));
        let announced = Announced {
            real: &real,
            screen: &screen,
        };
        screen.waiting(true);
        announced.open("https://id.test/a", Some("U-1")).unwrap();
        let offer = screen.offered().unwrap();
        assert_eq!(offer.url, "https://id.test/a");
        assert_eq!(offer.code.as_deref(), Some("U-1"));
        assert_eq!(*lock(&real.0), vec!["https://id.test/a".to_string()]);
        screen.waiting(false);
        assert!(screen.offered().is_none());
    }

    #[test]
    fn without_a_panel_the_link_is_a_notice() {
        let screen = screen();
        let real = Opened(Mutex::new(Vec::new()));
        let announced = Announced {
            real: &real,
            screen: &screen,
        };
        announced.open("https://id.test/a", None).unwrap();
        assert!(screen.offered().is_none());
        assert_eq!(lock(&real.0).len(), 1);
    }

    #[test]
    fn without_a_screen_the_sign_in_runs_in_place_and_cannot_be_cancelled() {
        let screen = screen();
        let ui = Arc::new(Mutex::new(Terminal::new(Vec::new(), Vec::new(), false)));
        let on = Signing {
            ui: &ui,
            screen: &screen,
            callback: &Untouched,
            interactive: false,
        };
        assert_eq!(signing(&on, "Connect x", || Ok(7)).unwrap(), Some(7));
        assert_eq!(
            signing(&on, "Connect x", || Err::<u8, _>("refused".to_string())),
            Err("refused".to_string())
        );
    }

    #[test]
    fn the_panel_shows_the_whole_link_on_every_row_and_the_code() {
        let theme = Theme::new(Level::TrueColor);
        let starting = described(&theme, None, 20);
        assert!(theme::strip(&starting.concat()).contains("Starting the sign-in"));
        let offer = Offer {
            url: "https://id.test/a-long-address".to_string(),
            code: Some("U-1".to_string()),
        };
        let lines = described(&theme, Some(&offer), 12);
        let rows: Vec<&String> = lines
            .iter()
            .filter(|row| row.contains("\x1b]8;id="))
            .collect();
        assert_eq!(rows.len(), 3);
        let shown: String = rows.iter().map(|row| theme::strip(row)).collect();
        assert_eq!(shown, "https://id.test/a-long-address");
        assert!(theme::strip(&lines.concat()).contains("Enter this code there: U-1"));
    }
}
