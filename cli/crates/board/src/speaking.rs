use crate::card::Card;
use crate::flow::Flow;
use crate::routes::Call;
use crate::web::asked;

pub const FIELD: &str = "language";
const ENGLISH: &str = "en";
const DRIVES: [&str; 7] = [
    "POST /api/cards/:id/start",
    "POST /api/cards/:id/plan",
    "POST /api/cards/:id/message",
    "POST /api/cards/:id/queued",
    "POST /api/cards/:id/answer",
    "POST /api/cards/:id/drawing",
    "POST /api/cards/:id/fix",
];

pub fn of(query: &str) -> Option<&'static str> {
    words::known(&asked(query, FIELD)?)
}

pub fn setting(card: &Card) -> Option<String> {
    let name = match card.text(FIELD) {
        "" => return None,
        ENGLISH => "default",
        code => words::name(code)?,
    };
    Some(format!("{FIELD}={name}"))
}

impl Flow {
    pub(crate) fn spoken(&self, call: &Call) {
        let Some(language) = of(call.query).filter(|_| DRIVES.contains(&call.route)) else {
            return;
        };
        self.store.changed((call.id, false), |card| {
            if !card.is(FIELD, language) {
                card.say(FIELD, language);
            }
        });
    }
}

#[cfg(test)]
mod tests;
