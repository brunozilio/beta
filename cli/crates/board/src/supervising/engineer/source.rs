use super::cases::CARD;
use super::misses::FIELD;
use super::owns;
use crate::board::Board;
use crate::card::Card;
use crate::supervising::signals::cost;
use crate::value::{list, text};
use json::Value;

const DAY: u64 = 24 * 60 * 60 * 1000;

pub fn source(board: &Board, card: &Card, id: &str) -> bool {
    let from = board.flow.store.get(id);
    if !from.is_some_and(|from| from.text("project") == card.text("project")) {
        return false;
    }
    let held = board.supervising.engineer.held();
    let mut own = held.cases.iter();
    let own = own.find(|case| text(case, CARD) == card.id());
    owns(card)
        && own.is_some_and(|case| {
            list(case, "tasks")
                .iter()
                .any(|task| text(task, "id") == id)
        })
}

pub fn spent(cards: &[Card], now: u64) -> f64 {
    let since = now.saturating_sub(DAY) as f64;
    let made = |card: &&Card| {
        let at = card.0.get("createdAt").and_then(Value::as_f64);
        !card.text(FIELD).is_empty() && at.unwrap_or(0.0) >= since
    };
    cards.iter().filter(made).filter_map(cost).sum()
}
