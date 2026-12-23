use super::desktop;
use super::guest::{Flag, REFUSED};
use super::phone::Started;
use crate::screen::{Can, Far, Screen, Unanswered, Whose};
use browser::relayed::Elsewhere;
use computer::{Consent, Decision, Desk, Wanted};
use harness::Parts;
use json::Value;
use sdk::{Front, Output, Question};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

const LOOK: Duration = Duration::from_millis(100);
const NOBODY: &str = "the computer of whoever sent this message cannot be driven from here: it needs their terminal, connected with a current version, on macOS or Linux with X11. Go on without the computer, or ask them to connect that way.";

const STOPPED: &str = "the computer stopped answering; ask the person to connect again";

struct Here<'a>(&'a dyn Front);

impl Consent for Here<'_> {
    fn ask(&self, wanted: &Wanted) -> Decision {
        let asked = desktop::question(wanted);
        let text = format!("{}\n{}", asked.title, asked.body.join("\n"));
        let choices: Vec<(String, String)> = asked
            .choices
            .iter()
            .map(|choice| (choice.clone(), String::new()))
            .collect();
        let question = Question {
            header: "computer",
            text: &text,
            choices: &choices,
            multi: false,
        };
        let answered = self.0.ask(&[question]);
        let picked = answered.and_then(|answers| answers.into_iter().next()?.pop());
        let at = picked.and_then(|picked| asked.choices.iter().position(|each| *each == picked));
        desktop::decided(at)
    }
}

pub struct Reacher<W: Write> {
    far: Far<W>,
    own: Mutex<Option<Desk>>,
}

#[derive(Default)]
pub struct Reaching {
    pub computer: Option<Arc<dyn computer::Hands>>,
    pub browser: Option<Arc<dyn Elsewhere>>,
    own: Option<Flag>,
}

struct Guarded {
    to: Arc<dyn Elsewhere>,
    visiting: Flag,
}

impl Elsewhere for Guarded {
    fn takes(&self) -> bool {
        self.to.takes() || (self.visiting)()
    }

    fn call(
        &self,
        name: &str,
        input: &Value,
        cancelled: &dyn Fn() -> bool,
    ) -> Option<Result<Value, String>> {
        let answered = self.to.call(name, input, cancelled);
        answered.or_else(|| (self.visiting)().then(|| Err(REFUSED.to_string())))
    }
}

impl Reaching {
    pub fn guarded(mut self, visiting: Flag) -> Reaching {
        self.browser = self
            .browser
            .map(|to| Arc::new(Guarded { to, visiting }) as Arc<dyn Elsewhere>);
        self
    }

    pub fn own_browser(&self) -> Flag {
        self.own.clone().unwrap_or_else(|| Arc::new(|| false))
    }

    pub fn fit(&self, parts: &mut Parts) {
        if let Some(hands) = &self.computer {
            parts.tools.extend(computer::tools(hands));
        }
        if let Some(far) = &self.browser {
            let reaching = browser::tools_reaching(far);
            parts
                .tools
                .retain(|tool| reaching.iter().all(|each| each.name() != tool.name()));
            parts.tools.extend(reaching);
        }
    }
}

pub fn reaching<W: Write + Send + 'static>(screen: &Screen<W>, started: Started) -> Reaching {
    let served = started == Started::Phone;
    let computed = desktop::present() || served;
    Reaching {
        computer: computed
            .then(|| Arc::new(Reacher::new(screen.far())) as Arc<dyn computer::Hands>),
        browser: served.then(|| Arc::new(Reacher::new(screen.far())) as Arc<dyn Elsewhere>),
        own: served.then(|| {
            let far = screen.far();
            Arc::new(move || matches!(far.whose(Can::Browse), Whose::Phone(_))) as Flag
        }),
    }
}

impl<W: Write + Send + 'static> Elsewhere for Reacher<W> {
    fn takes(&self) -> bool {
        matches!(self.far.whose(Can::Browse), Whose::Phone(_))
    }

    fn call(
        &self,
        name: &str,
        input: &Value,
        cancelled: &dyn Fn() -> bool,
    ) -> Option<Result<Value, String>> {
        let Whose::Phone(phone) = self.far.whose(Can::Browse) else {
            return None;
        };
        let path = format!("/browser/{name}");
        let answered = self.far.ask(phone, (&path, &input.to_json()), cancelled);
        Some(match answered {
            Ok((status, told)) => browsed(status, &told),
            Err(Unanswered::Cancelled) => Err("cancelled".to_string()),
            Err(Unanswered::Stopped) => Err(STOPPED.to_string()),
        })
    }
}

fn browsed(status: u16, told: &str) -> Result<Value, String> {
    let body = json::parse(told)
        .map_err(|_| "the computer sent an answer that cannot be read".to_string())?;
    if status == 200 {
        return Ok(body);
    }
    let problem = body.get("error").and_then(|error| error.get("message"));
    let problem = problem.and_then(Value::as_str);
    Err(problem.unwrap_or("the browser there refused").to_string())
}

impl<W: Write> Reacher<W> {
    pub fn new(far: Far<W>) -> Reacher<W> {
        Reacher {
            far,
            own: Mutex::new(None),
        }
    }

    fn here(&self, name: &str, input: &Value, front: &dyn Front) -> Result<Output, String> {
        let mut own = self.own.lock().unwrap_or_else(PoisonError::into_inner);
        if own.is_none() {
            *own = Some(desktop::desk()?);
        }
        let desk = own.as_mut().ok_or("this computer cannot be driven")?;
        let (cancel, done) = (AtomicBool::new(front.cancelled()), AtomicBool::new(false));
        thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    cancel.fetch_or(front.cancelled(), Ordering::SeqCst);
                    thread::sleep(LOOK);
                }
            });
            let outcome = desk.call(name, input, &Here(front), &cancel);
            done.store(true, Ordering::SeqCst);
            outcome
        })
    }
}

impl<W: Write + Send + 'static> computer::Hands for Reacher<W> {
    fn call(&self, name: &str, input: &Value, front: &dyn Front) -> Result<Output, String> {
        let phone = match self.far.whose(Can::Compute) {
            Whose::Phone(phone) => phone,
            Whose::Own => return self.here(name, input, front),
            Whose::Nobody => return Err(NOBODY.to_string()),
        };
        let path = format!("/computer/{name}");
        let cancelled = || front.cancelled();
        let answered = self.far.ask(phone, (&path, &input.to_json()), &cancelled);
        match answered {
            Ok((_, told)) => computer::decode(&told),
            Err(Unanswered::Cancelled) => Err("cancelled".to_string()),
            Err(Unanswered::Stopped) => Err(STOPPED.to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
