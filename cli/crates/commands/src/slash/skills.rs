use super::Command;
use crate::app::App;
use crate::views::panel;
use builtin::project::{self, Copied};
use words::tr;

pub struct Skills;

impl Command for Skills {
    fn name(&self) -> &'static str {
        "skills"
    }

    fn description(&self) -> &'static str {
        tr!(
            "list the skills; copy <names> writes the named skills and agents into the workspace to change them"
        )
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let mut words = args.split_whitespace();
        if words.next() == Some("copy") {
            let names: Vec<&str> = words.collect();
            if names.is_empty() {
                return Err(tr!(
                    "name the skills or agents to copy, as in /skills copy commit plan"
                )
                .to_string());
            }
            let copied = project::copy(app.host.lent.files, &app.host.root, &names)?;
            return panel::show(app, tr!("Skills copied"), &[&said(&copied)]);
        }
        let rows = app.session.skills();
        let width = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
        let line = |(name, about): &(&str, &str)| format!("/{name:<width$}  {about}");
        let lines: Vec<String> = rows.iter().map(line).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        panel::show(app, tr!("Skills"), &lines)
    }
}

fn said(copied: &Copied) -> String {
    let mut parts = vec![tr!(
        "copied {} into {}; commit them through a pull request, and they take effect the next time the program starts",
        copied.written.len(),
        toolbox::brand::folder()
    )];
    if !copied.kept.is_empty() {
        parts.push(tr!(
            "already there, left as they were: {}",
            copied.kept.join(", ")
        ));
    }
    if !copied.unknown.is_empty() {
        parts.push(tr!("no skill or agent named {}", copied.unknown.join(", ")));
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests;
