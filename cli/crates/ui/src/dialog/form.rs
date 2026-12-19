use super::draw::veiled;
use super::{Answer, Dialog};
use crate::keys::Key;
use crate::safe;
use words::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Pick,
    Open { multi: bool },
    Text,
    Secret,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub header: String,
    pub title: String,
    pub choices: Vec<(String, String)>,
    pub field: Field,
    pub needs: Option<(usize, String)>,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filled {
    Done(Vec<Vec<String>>),
    Back,
    Left,
}

impl Step {
    fn dialog(&self) -> Dialog {
        let mut dialog = self.shown();
        dialog.optional = self.optional;
        dialog
    }

    fn shown(&self) -> Dialog {
        let labels: Vec<&str> = self
            .choices
            .iter()
            .map(|(label, _)| label.as_str())
            .collect();
        let hints: Vec<&str> = self.choices.iter().map(|(_, hint)| hint.as_str()).collect();
        match self.field {
            Field::Secret => Dialog::secret(&self.title),
            Field::Text => Dialog::new(&self.title, &[], &[])
                .open_ended(&[], false)
                .with_fills(&self.choices),
            Field::Open { multi } => {
                Dialog::new(&self.title, &[], &labels).open_ended(&hints, multi)
            }
            Field::Pick => {
                let mut dialog = Dialog::new(&self.title, &[], &labels);
                dialog.hints = hints.iter().map(|hint| safe::styled(hint)).collect();
                dialog
            }
        }
    }

    fn typed(&self) -> bool {
        matches!(self.field, Field::Text | Field::Secret)
    }
}

pub(super) struct Form {
    pub(super) steps: Vec<Step>,
    pub(super) dialogs: Vec<Dialog>,
    pub(super) review: Dialog,
    pub(super) at: usize,
    answered: Vec<bool>,
    back: bool,
    went_back: bool,
}

impl Form {
    pub(super) fn new(mut steps: Vec<Step>, submit: &str, back: bool) -> Form {
        for step in &mut steps {
            step.header = safe::styled(&step.header);
            step.title = safe::styled(&step.title);
        }
        let mut form = Form {
            dialogs: steps.iter().map(Step::dialog).collect(),
            answered: vec![false; steps.len()],
            review: Dialog::new(tr!("Review your answers"), &[], &[submit, tr!("Cancel")]),
            steps,
            at: 0,
            back,
            went_back: false,
        };
        form.review.body = form.summary();
        form
    }

    pub(super) fn single(&self) -> bool {
        self.steps.len() == 1
    }

    pub(super) fn done(&self, index: usize) -> bool {
        let optional = self.steps.get(index).is_some_and(|step| step.optional);
        self.answered.get(index).copied().unwrap_or(false)
            && (optional
                || self
                    .dialogs
                    .get(index)
                    .is_some_and(|dialog| !dialog.picked().is_empty()))
    }

    fn active(&self, index: usize) -> bool {
        let Some((needed, label)) = self.steps.get(index).and_then(|step| step.needs.as_ref())
        else {
            return true;
        };
        self.done(*needed)
            && self
                .dialogs
                .get(*needed)
                .is_some_and(|dialog| dialog.picked().contains(label))
    }

    pub(super) fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.steps.len())
            .filter(|&index| self.active(index))
            .collect();
        if !self.single() && self.complete() {
            order.push(self.steps.len());
        }
        order
    }

    fn complete(&self) -> bool {
        (0..self.steps.len()).all(|index| !self.active(index) || self.done(index))
    }

    pub(super) fn current(&self) -> &Dialog {
        self.dialogs.get(self.at).unwrap_or(&self.review)
    }

    fn current_mut(&mut self) -> &mut Dialog {
        self.dialogs.get_mut(self.at).unwrap_or(&mut self.review)
    }

    pub(super) fn typing(&self) -> Option<(usize, usize)> {
        let hidden = self.steps.get(self.at).map(|step| step.field) == Some(Field::Secret);
        let dialog = self.current();
        if hidden || dialog.filling.is_some() {
            return None;
        }
        let length = dialog.length();
        dialog
            .on_other()
            .then(|| (dialog.caret.min(length), length))
    }

    pub(super) fn answer(&mut self, key: &Key) -> Answer {
        let typing = self.typing();
        let answer = match key {
            Key::Tab => self.go(1),
            Key::BackTab => self.go(-1),
            Key::Left if typing.is_none_or(|(caret, _)| caret == 0) => self.go(-1),
            Key::Right if typing.is_none_or(|(caret, length)| caret == length) => self.go(1),
            _ => {
                let answer = self.current_mut().answer(key);
                self.settle(answer)
            }
        };
        self.review.body = self.summary();
        answer
    }

    pub(super) fn tap(&mut self, row: usize) -> Answer {
        let answer = self.current_mut().tap(row);
        let answer = self.settle(answer);
        self.review.body = self.summary();
        answer
    }

    pub(super) fn filled(&self, finished: bool) -> Filled {
        if finished {
            let answers = (0..self.steps.len()).map(|index| match self.active(index) {
                true => self.dialogs[index].picked(),
                false => Vec::new(),
            });
            return Filled::Done(answers.collect());
        }
        match self.went_back {
            true => Filled::Back,
            false => Filled::Left,
        }
    }

    fn go(&mut self, step: isize) -> Answer {
        self.keep();
        if step > 0 && !self.done(self.at) {
            return None;
        }
        let order = self.order();
        let place = order
            .iter()
            .position(|&index| index == self.at)
            .unwrap_or(0);
        let next = place as isize + step;
        if next < 0 {
            self.went_back = self.back;
            return self.back.then_some(None);
        }
        if let Some(&index) = order.get(next as usize) {
            self.at = index;
            let dialog = self.current_mut();
            dialog.caret = if step < 0 { 0 } else { dialog.length() };
        }
        None
    }

    fn keep(&mut self) {
        let Some(step) = self.steps.get(self.at) else {
            return;
        };
        if step.typed() && (step.optional || !self.current().picked().is_empty()) {
            self.answered[self.at] = true;
        }
    }

    fn settle(&mut self, answer: Answer) -> Answer {
        let Some(Some(index)) = answer else {
            return answer;
        };
        if self.at == self.steps.len() {
            return Some(if index == 0 { Some(0) } else { None });
        }
        self.answered[self.at] = true;
        self.current_mut().selected = index;
        if self.single() {
            return Some(Some(0));
        }
        self.at = self.next_open();
        None
    }

    fn next_open(&self) -> usize {
        let review = self.steps.len();
        let order = self.order();
        let mut after = order.iter().skip_while(|&&index| index != self.at).skip(1);
        after
            .find(|&&index| index == review || !self.done(index))
            .copied()
            .unwrap_or(self.at)
    }

    fn summary(&self) -> Vec<String> {
        let mut lines = vec![String::new()];
        for index in (0..self.steps.len()).filter(|&index| self.active(index)) {
            let step = &self.steps[index];
            let picked = self.dialogs[index].picked();
            let shown = match step.field {
                Field::Secret => veiled(&picked.concat()).to_string(),
                _ => picked.join(", "),
            };
            lines.push(format!("● {}", step.header));
            lines.push(format!("  → {shown}"));
        }
        lines
    }
}

impl Dialog {
    pub fn form(steps: Vec<Step>, submit: &str, back: bool) -> Dialog {
        let mut dialog = Dialog::new("", &[], &[]);
        dialog.form = Some(Box::new(Form::new(steps, submit, back)));
        dialog
    }

    pub fn filled(&self, finished: bool) -> Filled {
        self.form
            .as_ref()
            .map_or(Filled::Left, |form| form.filled(finished))
    }
}

#[cfg(test)]
mod tests;
