use crate::board::Board;
use crate::jobs::running;
use crate::opinion;
use crate::store::Store;

fn working(store: &Store) -> usize {
    let cards = store.all().into_iter();
    cards
        .filter(|card| card.works() || running(card) > 0 || opinion::reads(card))
        .count()
}

impl Board {
    pub fn working(&self) -> usize {
        let own = self.mine.all();
        let consoles = own.iter().chain([&self.console]);
        let consoles: usize = consoles.map(|each| working(&each.runner.store)).sum();
        working(&self.flow.store) + consoles
    }
}

#[cfg(test)]
mod tests;
