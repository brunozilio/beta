use crate::board::Board;
use crate::due::owed;
use crate::jobs::running;
use crate::opinion;
use crate::store::Store;

fn working(store: &Store, errand: impl Fn(&str) -> bool) -> usize {
    let cards = store.all().into_iter();
    cards
        .filter(|card| {
            let agent = card.works() || running(card) > 0 || opinion::reads(card);
            agent || owed(card) || errand(card.id())
        })
        .count()
}

impl Board {
    pub fn working(&self) -> usize {
        let own = self.mine.all();
        let consoles = own.iter().chain([&self.console]);
        let consoles: usize = consoles
            .map(|each| working(&each.runner.store, |_| false))
            .sum();
        working(&self.flow.store, |id| self.flow.errands.on(id)) + consoles
    }
}

#[cfg(test)]
mod tests;
