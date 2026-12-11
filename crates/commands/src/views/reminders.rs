use crate::app::App;
use crate::slash::back;
use crate::views::config::switch;
use sys::tr;

pub(crate) fn summary(app: &App) -> String {
    let all = app.session.reminders();
    match all.iter().filter(|(_, on)| !on).count() {
        0 => tr!("all on").to_string(),
        off if off == all.len() => tr!("all off").to_string(),
        off => tr!("{} off", off),
    }
}

pub(crate) fn open(app: &mut App) -> Result<(), String> {
    loop {
        let all = app.session.reminders();
        let names = all.iter().map(|(name, _)| name.len());
        let width = names.max().unwrap_or_default();
        let rows: Vec<String> = all
            .iter()
            .map(|(name, on)| format!("{name:<width$}  {}", switch(*on)))
            .collect();
        let mut choices: Vec<&str> = rows.iter().map(String::as_str).collect();
        choices.push(back());
        let picked = app.console.pick(tr!("Reminders"), &choices)?;
        let Some((name, on)) = picked.and_then(|at| all.get(at)) else {
            return Ok(());
        };
        app.session.set_reminder(name, !on)?;
    }
}
