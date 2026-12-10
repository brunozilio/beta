use super::{config, install};
use crate::app::App;
use crate::console::Seen;
use builtin::tools::lsp::bundle::{self, Answer};

const TITLE: &str = "Language server recommendation";
const WHY: &str =
    "A language server gives the agent go-to-definition, references and error checking.";
const CHOICES: [&str; 4] = [
    "Install",
    "Not now",
    "Never for this language",
    "Disable all recommendations",
];
const ANSWERS: [Answer; 4] = [
    Answer::Install,
    Answer::NotNow,
    Answer::Never,
    Answer::Disable,
];
const WAIT_MS: i64 = 30_000;

pub fn offer(app: &mut App) -> Result<(), String> {
    let config = config(app);
    let (languages, host) = (&app.languages, app.host);
    let place = (host.home.as_str(), host.shell);
    let found = bundle::recommend(&languages.touched, &languages.bundles, &config, place);
    let Some(offer) = found else {
        return Ok(());
    };
    let question = format!("Install the {} language server?", offer.bundle.label);
    let triggered = format!("Triggered by: {}", offer.extension);
    let started = host.clock.now_ms();
    let mut expired = || host.clock.now_ms() - started >= WAIT_MS;
    let body = [question.as_str(), WHY, triggered.as_str()];
    let seen = app.console.watch(TITLE, &body, &CHOICES, &mut expired)?;
    let answer = match seen {
        Seen::Picked(at) => ANSWERS.get(at).copied().unwrap_or(Answer::NotNow),
        Seen::Closed => Answer::NotNow,
        Seen::Changed => Answer::Ignored,
    };
    let language = offer.bundle.language;
    if let Some((key, value)) = bundle::answered(&config, language, answer) {
        app.session.set_section(key, Some(value))?;
    }
    match answer {
        Answer::Install => install(app, &offer.bundle),
        _ => Ok(()),
    }
}
