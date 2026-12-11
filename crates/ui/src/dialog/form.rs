use super::{Answer, Dialog};
use crate::keys::Key;
use sys::tr;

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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filled {
    Done(Vec<Vec<String>>),
    Back,
    Left,
}

impl Step {
    fn dialog(&self) -> Dialog {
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
                dialog.hints = hints.iter().map(|hint| hint.to_string()).collect();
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
    pub(super) fn new(steps: Vec<Step>, submit: &str, back: bool) -> Form {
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
        self.answered.get(index).copied().unwrap_or(false)
            && self
                .dialogs
                .get(index)
                .is_some_and(|dialog| !dialog.picked().is_empty())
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
        let typed = self.steps.get(self.at).is_some_and(Step::typed);
        if typed && !self.current().picked().is_empty() {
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
                Field::Secret => "•".repeat(picked.concat().chars().count()),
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
mod tests {
    use super::*;
    use crate::theme::{Level, Theme};

    fn step(header: &str, choices: &[&str], field: Field) -> Step {
        Step {
            header: header.to_string(),
            title: format!("{header}?"),
            choices: choices
                .iter()
                .map(|label| (label.to_string(), String::new()))
                .collect(),
            field,
            needs: None,
        }
    }

    fn drawn(dialog: &Dialog) -> String {
        dialog.lines(&Theme::new(Level::Plain), 80).join("\n")
    }

    fn typed(dialog: &mut Dialog, text: &str) {
        dialog.answer(&Key::Text(text.to_string()));
    }

    fn sonar() -> Vec<Step> {
        let mut address = step("Address", &[], Field::Text);
        address.needs = Some((0, "Self-hosted".to_string()));
        vec![
            step("Where", &["Cloud", "Self-hosted"], Field::Pick),
            address,
            step("Token", &[], Field::Secret),
        ]
    }

    fn stack_and_name() -> Dialog {
        let steps = vec![
            step("Stack", &["Rust", "Go"], Field::Pick),
            step("Name", &[], Field::Text),
        ];
        Dialog::form(steps, "Submit", false)
    }

    #[test]
    fn a_form_shows_its_steps_as_tabs_and_an_answer_moves_to_the_next() {
        let mut form = stack_and_name();
        let text = drawn(&form);
        assert!(text.contains("│  ☐ Stack   ☐ Name  "), "{text}");
        assert!(!text.contains("Submit"), "{text}");
        let top = text.lines().nth(1).unwrap_or_default();
        assert!(!top.contains('←') && !top.contains('→'), "{top}");
        assert!(text.contains("←→ or tab to switch"), "{text}");
        assert_eq!(form.answer(&Key::Text("2".into())), None);
        let text = drawn(&form);
        assert!(text.contains("☒ Stack") && text.contains("Name?"), "{text}");
        typed(&mut form, "ab");
        assert_eq!(form.answer(&Key::Enter), None);
        let text = drawn(&form);
        assert!(
            text.contains("✔ Submit") && text.contains("Review your answers"),
            "{text}"
        );
        assert_eq!(form.answer(&Key::Enter), Some(Some(0)));
        let want = vec![vec!["Go".to_string()], vec!["ab".to_string()]];
        assert_eq!(form.filled(true), Filled::Done(want));
    }

    #[test]
    fn left_moves_the_caret_in_a_field_and_from_its_start_goes_back_keeping_the_answers() {
        let mut form = stack_and_name();
        form.answer(&Key::Text("2".into()));
        typed(&mut form, "ab");
        assert_eq!(form.answer(&Key::Left), None);
        assert_eq!(form.answer(&Key::Left), None);
        assert!(drawn(&form).contains("Name?"));
        assert_eq!(form.answer(&Key::Left), None);
        let text = drawn(&form);
        assert!(
            text.contains("❯ 2. Go") && text.contains("☒ Name"),
            "{text}"
        );
        assert_eq!(form.answer(&Key::Left), None);
        assert!(drawn(&form).contains("Stack?"));
        assert_eq!(form.answer(&Key::Tab), None);
        assert!(drawn(&form).contains("ab"));
        form.answer(&Key::Tab);
        form.answer(&Key::Left);
        assert!(drawn(&form).contains("Name?"));
        form.answer(&Key::Left);
        assert!(drawn(&form).contains("Stack?"), "{}", drawn(&form));
    }

    #[test]
    fn the_arrows_never_stop_in_a_hidden_field() {
        let steps = vec![
            step("E-mail", &[], Field::Text),
            step("Token", &[], Field::Secret),
        ];
        let mut form = Dialog::form(steps, "Connect", false);
        typed(&mut form, "me@x.io");
        form.answer(&Key::Tab);
        typed(&mut form, "sk-123");
        form.answer(&Key::Right);
        assert!(drawn(&form).contains("Review your answers"));
        form.answer(&Key::Left);
        form.answer(&Key::Left);
        assert!(drawn(&form).contains("E-mail?"), "{}", drawn(&form));
    }

    #[test]
    fn a_step_left_empty_cannot_be_passed_and_connect_shows_only_when_all_are_filled() {
        let steps = vec![
            step("E-mail", &[], Field::Text),
            step("Token", &[], Field::Secret),
        ];
        let mut form = Dialog::form(steps, "Connect", true);
        for key in [Key::Tab, Key::Right, Key::Enter] {
            assert_eq!(form.answer(&key), None);
            assert!(drawn(&form).contains("E-mail?"), "{}", drawn(&form));
        }
        typed(&mut form, "me@x.io");
        form.answer(&Key::Tab);
        let text = drawn(&form);
        assert!(
            text.contains("Token?") && !text.contains("Connect"),
            "{text}"
        );
        form.answer(&Key::Tab);
        assert!(drawn(&form).contains("Token?"));
        typed(&mut form, "sk-123");
        assert_eq!(form.answer(&Key::Enter), None);
        let text = drawn(&form);
        assert!(text.contains("✔ Connect"), "{text}");
        assert!(
            text.contains("● E-mail") && text.contains("→ me@x.io"),
            "{text}"
        );
        assert!(
            text.contains("→ ••••••") && !text.contains("sk-123"),
            "{text}"
        );
        form.answer(&Key::Left);
        form.answer(&Key::Left);
        form.answer(&Key::End);
        for _ in 0..7 {
            form.answer(&Key::Backspace);
        }
        form.answer(&Key::Tab);
        let text = drawn(&form);
        assert!(
            text.contains("E-mail?") && !text.contains("Connect"),
            "{text}"
        );
        typed(&mut form, "you@x.io");
        form.answer(&Key::Enter);
        assert!(drawn(&form).contains("✔ Connect"));
        assert_eq!(form.answer(&Key::Text("1".into())), Some(Some(0)));
        let want = vec![vec!["you@x.io".to_string()], vec!["sk-123".to_string()]];
        assert_eq!(form.filled(true), Filled::Done(want));
    }

    #[test]
    fn a_step_that_needs_an_answer_shows_only_after_that_answer() {
        let mut form = Dialog::form(sonar(), "Connect", false);
        assert!(!drawn(&form).contains("Address"));
        form.answer(&Key::Enter);
        let text = drawn(&form);
        assert!(
            !text.contains("Address") && text.contains("Token?"),
            "{text}"
        );
        form.answer(&Key::BackTab);
        form.answer(&Key::Down);
        form.answer(&Key::Enter);
        let text = drawn(&form);
        assert!(
            text.contains("☐ Address") && text.contains("Address?"),
            "{text}"
        );
        typed(&mut form, "https://sonar.x");
        form.answer(&Key::Enter);
        typed(&mut form, "t");
        form.answer(&Key::Enter);
        assert_eq!(form.answer(&Key::Enter), Some(Some(0)));
        let Filled::Done(answers) = form.filled(true) else {
            panic!("the form was not done");
        };
        assert_eq!(answers[0], vec!["Self-hosted".to_string()]);
        assert_eq!(answers[1], vec!["https://sonar.x".to_string()]);
    }

    #[test]
    fn left_on_the_first_step_goes_back_only_when_there_is_somewhere_to_go() {
        let mut stays = Dialog::form(sonar(), "Connect", false);
        assert_eq!(stays.answer(&Key::Left), None);
        assert!(drawn(&stays).contains("Where?"));
        let mut leaves = Dialog::form(sonar(), "Connect", true);
        assert_eq!(leaves.answer(&Key::Left), Some(None));
        assert_eq!(leaves.filled(false), Filled::Back);
        let mut cancelled = Dialog::form(sonar(), "Connect", true);
        assert_eq!(cancelled.answer(&Key::Escape), Some(None));
        assert_eq!(cancelled.filled(false), Filled::Left);
    }

    #[test]
    fn a_single_step_has_no_tabs_and_its_answer_ends_the_form() {
        let steps = vec![step("Stack", &["Rust", "Go"], Field::Open { multi: false })];
        let mut form = Dialog::form(steps, "Submit", false);
        let text = drawn(&form);
        assert!(!text.contains("Submit") && !text.contains('←'), "{text}");
        assert_eq!(form.answer(&Key::Text("r".into())), Some(Some(0)));
        assert_eq!(
            form.filled(true),
            Filled::Done(vec![vec!["Rust".to_string()]])
        );
    }

    #[test]
    fn a_tap_answers_the_step_on_screen_and_moves_on() {
        let steps = vec![
            step("Stack", &["Rust", "Go"], Field::Pick),
            step("Name", &[], Field::Text),
        ];
        let mut form = Dialog::form(steps, "Submit", false);
        let lines = form.lines(&Theme::new(Level::Plain), 40);
        let go = lines.iter().position(|line| line.contains("Go")).unwrap();
        let row = form.choice_at(go, 40).unwrap();
        assert_eq!(form.tap(row), None);
        assert!(drawn(&form).contains("Name?"));
    }

    #[test]
    fn the_caret_of_a_field_in_a_form_sits_below_the_tabs() {
        let steps = vec![
            step("E-mail", &[], Field::Text),
            step("Token", &[], Field::Secret),
        ];
        let mut form = Dialog::form(steps, "Connect", false);
        typed(&mut form, "abc");
        let lines = form.lines(&Theme::new(Level::Plain), 60);
        let (row, column) = form.cursor().unwrap();
        let before: String = lines[row].chars().take(column).collect();
        assert!(before.ends_with("abc"), "{lines:?} {column}");
    }
}
