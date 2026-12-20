use super::{Screen, lock};
use commands::{Filled, Step};
use std::io::Write;
use ui::terminal::{self, Field};

impl<W: Write + Send + 'static> Screen<W> {
    pub(super) fn filled(
        &self,
        steps: &[Step],
        submit: &str,
        back: bool,
    ) -> Result<Filled, String> {
        self.dialogued(steps.first().map_or(submit, |step| &step.title));
        let view = match steps.iter().any(|step| step.secret) {
            true => self.private(),
            false => self.commanding(),
        };
        let steps = steps.iter().map(step).collect();
        let filled = lock(&view).form(steps, submit, back, &mut || false)?;
        Ok(match filled {
            terminal::Filled::Done(answers) => {
                Filled::Done(answers.iter().map(|picked| picked.join(", ")).collect())
            }
            terminal::Filled::Back => Filled::Back,
            terminal::Filled::Left => Filled::Left,
        })
    }
}

fn step(step: &Step) -> terminal::Step {
    let field = match (step.secret, step.choices.is_empty()) {
        (true, _) => Field::Secret,
        (false, true) => Field::Text,
        (false, false) => Field::Pick,
    };
    terminal::Step {
        header: step.header.clone(),
        title: step.title.clone(),
        choices: match field {
            Field::Text => step.fills.clone(),
            _ => step
                .choices
                .iter()
                .map(|choice| (choice.clone(), String::new()))
                .collect(),
        },
        field,
        needs: step.needs.clone(),
        optional: step.optional,
    }
}
