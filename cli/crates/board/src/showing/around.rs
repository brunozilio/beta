use super::Showing;
use crate::rewording::{each_in, reword, reworded};
use crate::value::within;
use json::Value;

impl Showing {
    pub(super) fn around(self, value: &mut Value) {
        reword(value, "error", &|words| self.told(words));
        reworded(value, "problems", &|words| self.problem(words));
        for (name, why) in [("opinion", "error"), ("gate", "failed")] {
            if let Some(held) = within(value, name) {
                reword(held, why, &|words| self.told(words));
            }
        }
        if let Some(menu) = within(value, "menu") {
            each_in(menu, "entries", |entry| {
                reword(entry, "description", &|words| self.exact(words));
            });
        }
    }
}
