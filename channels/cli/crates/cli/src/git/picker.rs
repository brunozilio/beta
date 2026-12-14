use super::args::Wanted;
use std::io::Write;
use ui::terminal::{Checked, Terminal};
use words::tr;

pub fn picked<W: Write>(
    term: &mut Terminal<W>,
    wanted: &Wanted,
    names: Vec<String>,
) -> Result<Option<Vec<String>>, String> {
    if names.len() < 2 || !term.interactive() {
        return Ok(Some(names));
    }
    let title = tr!(
        "Which repositories of {} do you want to clone?",
        wanted.owner
    );
    let body = tr!("{} repositories match {}", names.len(), wanted.pattern);
    let items: Vec<&str> = names.iter().map(String::as_str).collect();
    let buttons = [tr!("Clone"), tr!("Cancel")];
    let checked = term.checklist(&title, &[&body], &items, &buttons)?;
    Ok(match checked {
        Some(Checked { button: 0, picked }) => Some(picked),
        _ => None,
    })
}
