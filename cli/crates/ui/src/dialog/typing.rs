use super::Dialog;
use words::tr;

#[derive(Clone, Copy)]
pub(super) enum Typing {
    Search,
    Fill,
    Suggested,
    Field,
    Type,
    Multi,
    Checklist,
    Pick,
}

impl Dialog {
    pub(super) fn typing(&self) -> Typing {
        if self.buttons > 0 {
            Typing::Checklist
        } else if self.search.is_some() {
            Typing::Search
        } else if self.filling.is_some() {
            Typing::Fill
        } else if self.field() && !self.fills.is_empty() {
            Typing::Suggested
        } else if self.field() {
            Typing::Field
        } else if self.on_other() {
            Typing::Type
        } else if self.marked.is_some() {
            Typing::Multi
        } else {
            Typing::Pick
        }
    }

    pub(super) fn footer(&self) -> &'static str {
        match self.typing() {
            Typing::Search if self.turns() => {
                tr!("type to search · ←→ to change · enter · ↑↓ · esc to cancel")
            }
            Typing::Search => tr!("type to search · enter · ↑↓ · esc to cancel"),
            Typing::Fill => tr!("enter to fill · ↑↓ · esc to cancel"),
            Typing::Suggested => {
                tr!("type your answer · ↓ for suggestions · enter to submit · esc to cancel")
            }
            Typing::Field => {
                tr!("type your answer · ←→ to move · enter to submit · esc to cancel")
            }
            Typing::Type => tr!("type your answer · enter to submit · ↑↓ · esc to cancel"),
            Typing::Multi => tr!("space or 1-9 to toggle · enter to submit · ↑↓ · esc to cancel"),
            Typing::Checklist => {
                tr!("space or enter to toggle · enter on a button · ↑↓ · esc to cancel")
            }
            Typing::Pick => tr!("enter to select · ↑↓ · 1-9 or letter · esc to cancel"),
        }
    }
}
