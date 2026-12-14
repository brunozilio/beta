use crate::app::App;
use crate::slash::back;
use crate::views::{lsp, reminders, styles};
use builtin::hooks::guardrails::{WORKTREE_GUARDRAIL, worktree_guardrail};
use builtin::hooks::language::{self, LANGUAGE_KEY};
use builtin::tools::advisor::{ADVISOR_KEY, chosen};
use builtin::veil;
use json::Value;
use sys::tr;

const DEFAULT: &str = "default";
const LANGUAGES: [&str; 6] = [
    "English",
    "Portuguese",
    "Spanish",
    "French",
    "German",
    "Italian",
];

#[derive(Clone, Copy)]
enum Setting {
    Language,
    Style,
    Advisor,
    Suggestions,
    Insights,
    Worktree,
    Hidden,
    Reminders,
    Meter,
    Code,
    Lsp,
}

const SETTINGS: [Setting; 11] = [
    Setting::Language,
    Setting::Style,
    Setting::Advisor,
    Setting::Suggestions,
    Setting::Insights,
    Setting::Worktree,
    Setting::Hidden,
    Setting::Reminders,
    Setting::Meter,
    Setting::Code,
    Setting::Lsp,
];

impl Setting {
    fn name(self) -> &'static str {
        match self {
            Setting::Language => tr!("Language"),
            Setting::Style => tr!("Output style"),
            Setting::Advisor => tr!("Advisor"),
            Setting::Suggestions => tr!("Suggestions"),
            Setting::Insights => tr!("Insights"),
            Setting::Worktree => tr!("Worktree guardrail"),
            Setting::Hidden => tr!("Hide secrets from the model"),
            Setting::Reminders => tr!("Reminders"),
            Setting::Meter => tr!("Meter"),
            Setting::Code => tr!("Code mode"),
            Setting::Lsp => tr!("Language servers"),
        }
    }

    fn turns(self) -> bool {
        !matches!(self, Setting::Reminders | Setting::Lsp)
    }

    fn value(self, app: &App) -> String {
        match self {
            Setting::Language => chosen_language(app).to_string(),
            Setting::Style => app.session.style().to_string(),
            Setting::Advisor => switch(chosen(app.session.section(ADVISOR_KEY))).to_string(),
            Setting::Suggestions => {
                switch(crate::switches::on(&app.session, crate::switches::SUGGEST)).to_string()
            }
            Setting::Insights => {
                switch(crate::switches::on(&app.session, crate::switches::INSIGHTS)).to_string()
            }
            Setting::Worktree => switch(guarded(app)).to_string(),
            Setting::Hidden => switch(hidden(app)).to_string(),
            Setting::Reminders => reminders::summary(app),
            Setting::Meter => {
                switch(crate::switches::on(&app.session, crate::switches::METER)).to_string()
            }
            Setting::Code => switch(crate::switches::on(
                &app.session,
                crate::switches::CODE_MODE,
            ))
            .to_string(),
            Setting::Lsp => lsp::summary(app),
        }
    }
}

fn hidden(app: &App) -> bool {
    !matches!(app.session.section(veil::SWITCH), Some(Value::Bool(false)))
}

fn guarded(app: &App) -> bool {
    worktree_guardrail(app.session.section(WORKTREE_GUARDRAIL))
}

pub(crate) fn switch(on: bool) -> &'static str {
    if on { tr!("on") } else { tr!("off") }
}

pub fn open(app: &mut App, wanted: &str) -> Result<(), String> {
    match wanted.split_once(' ').unwrap_or((wanted, "")) {
        ("", _) => settings(app),
        ("language", "") => pick_language(app),
        ("language", language) => set_language(app, language),
        (other, _) => Err(tr!(
            "`{}` is not a setting /config changes by name; type /config to see them all, or /config language <name>",
            other
        )),
    }
}

fn settings(app: &mut App) -> Result<(), String> {
    loop {
        let rows = rows(app);
        let mut choices: Vec<&str> = rows.iter().map(String::as_str).collect();
        choices.push(back());
        let mut turns: Vec<bool> = SETTINGS.iter().map(|setting| setting.turns()).collect();
        turns.push(false);
        let picked = app.console.turn(tr!("Settings"), &choices, &turns)?;
        match picked.and_then(|(at, step)| SETTINGS.get(at).map(|setting| (*setting, step))) {
            Some((setting, 0)) => change(app, setting)?,
            Some((setting, step)) => turn(app, setting, step)?,
            None => return Ok(()),
        }
    }
}

fn rows(app: &App) -> Vec<String> {
    let names = SETTINGS
        .iter()
        .map(|setting| setting.name().chars().count());
    let width = names.max().unwrap_or_default();
    SETTINGS
        .iter()
        .map(|setting| {
            let value = setting.value(app);
            match setting.turns() {
                true => format!("{:<width$}  ‹ {value} ›", setting.name()),
                false => format!("{:<width$}    {value}", setting.name()),
            }
        })
        .collect()
}

fn turn(app: &mut App, setting: Setting, step: isize) -> Result<(), String> {
    match setting {
        Setting::Language => {
            let mut names = vec![DEFAULT];
            names.extend(LANGUAGES);
            let current = chosen_language(app).to_string();
            let next = next(&names, &current, step);
            set_language(app, next)
        }
        Setting::Style => {
            let names: Vec<&str> = styles::listed(app).iter().map(|(name, _)| *name).collect();
            let current = app.session.style().to_string();
            let next = next(&names, &current, step);
            styles::open(app, next)
        }
        _ => change(app, setting),
    }
}

fn next<'a>(names: &[&'a str], current: &str, step: isize) -> &'a str {
    let count = names.len() as isize;
    let at = names
        .iter()
        .position(|name| name.eq_ignore_ascii_case(current))
        .map_or(if step > 0 { -1 } else { 0 }, |at| at as isize);
    names[(at + step).rem_euclid(count) as usize]
}

fn change(app: &mut App, setting: Setting) -> Result<(), String> {
    let on = match setting {
        Setting::Language => return pick_language(app),
        Setting::Style => return styles::open(app, ""),
        Setting::Reminders => return reminders::open(app),
        Setting::Lsp => return lsp::handle(app, ""),
        Setting::Advisor => {
            let on = !chosen(app.session.section(ADVISOR_KEY));
            let value = Some(json::Value::Bool(on));
            app.session.set_section(ADVISOR_KEY, value).map(|()| on)?
        }
        Setting::Suggestions => {
            let on = !crate::switches::on(&app.session, crate::switches::SUGGEST);
            crate::switches::set(&mut app.session, crate::switches::SUGGEST, on).map(|()| on)?
        }
        Setting::Insights => {
            let on = !crate::switches::on(&app.session, crate::switches::INSIGHTS);
            crate::switches::set(&mut app.session, crate::switches::INSIGHTS, on).map(|()| on)?
        }
        Setting::Meter => {
            let on = !crate::switches::on(&app.session, crate::switches::METER);
            crate::switches::set(&mut app.session, crate::switches::METER, on).map(|()| on)?
        }
        Setting::Code => {
            let on = !crate::switches::on(&app.session, crate::switches::CODE_MODE);
            crate::switches::set(&mut app.session, crate::switches::CODE_MODE, on)?;
            return app.console.brief(&tr!(
                "Code mode turned {}; it takes effect when the program starts again",
                switch(on)
            ));
        }
        Setting::Hidden => {
            let on = !hidden(app);
            let kept = (!on).then_some(Value::Bool(false));
            app.session.set_section(veil::SWITCH, kept).map(|()| on)?
        }
        Setting::Worktree => {
            let on = !guarded(app);
            let kept = (!on).then_some(Value::Bool(false));
            app.session
                .set_section(WORKTREE_GUARDRAIL, kept)
                .map(|()| on)?
        }
    };
    app.console
        .brief(&tr!("{} turned {}", setting.name(), switch(on)))
}

fn pick_language(app: &mut App) -> Result<(), String> {
    let current = chosen_language(app).to_string();
    let mut names = vec![DEFAULT];
    names.extend(LANGUAGES);
    let mut labels: Vec<String> = names
        .iter()
        .map(|name| language_label(name, &current))
        .collect();
    labels.extend([tr!("Other"), back()].map(str::to_string));
    let shown: Vec<&str> = labels.iter().map(String::as_str).collect();
    match app.console.pick(language_title(), &shown)? {
        Some(at) if at < names.len() => set_language(app, names[at]),
        Some(at) if at == names.len() => typed_language(app),
        _ => Ok(()),
    }
}

fn language_label(name: &str, current: &str) -> String {
    let about = match name {
        DEFAULT => format!("  {}", tr!("the language you write in")),
        _ => String::new(),
    };
    let mark = if name.eq_ignore_ascii_case(current) {
        tr!("  (current)")
    } else {
        ""
    };
    format!("{name}{about}{mark}")
}

fn typed_language(app: &mut App) -> Result<(), String> {
    match app.console.text(language_title())? {
        Some(typed) if !typed.trim().is_empty() => set_language(app, &typed),
        _ => Ok(()),
    }
}

fn set_language(app: &mut App, wanted: &str) -> Result<(), String> {
    let wanted = wanted.trim();
    let known = LANGUAGES
        .iter()
        .find(|name| name.eq_ignore_ascii_case(wanted));
    let value = language::checked(known.copied().unwrap_or(wanted))?;
    app.session.set_section(LANGUAGE_KEY, value)?;
    sys::words::choose(chosen_language(app));
    app.menus(&[]);
    let said = match chosen_language(app) {
        DEFAULT => tr!("The agent replies in the language you write in").to_string(),
        language => tr!("The agent replies in {} from the next message", language),
    };
    app.console.brief(&said)
}

fn chosen_language<'a>(app: &'a App) -> &'a str {
    language::chosen(app.session.section(LANGUAGE_KEY))
}

fn language_title() -> &'static str {
    tr!("Language of the screen and of the agent's replies")
}
