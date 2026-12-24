use crate::board::Board;
use crate::card::Card;
use crate::due::owed;
use crate::jobs::running;
use crate::opinion;
use crate::store::Store;

fn working(store: &Store, errand: impl Fn(&str) -> bool, but: fn(&Card) -> bool) -> usize {
    let counts = |card: &&Card| {
        let agent = card.works() || running(card) > 0 || opinion::reads(card);
        (agent || owed(card) || errand(card.id())) && !but(card)
    };
    store.look(|cards| cards.iter().filter(counts).count())
}

impl Board {
    pub fn working(&self) -> usize {
        self.working_but(|_| false)
    }

    pub(crate) fn working_but(&self, but: fn(&Card) -> bool) -> usize {
        let own = self.mine.all();
        let consoles = own.iter().chain([&self.console]);
        let consoles: usize = consoles
            .map(|each| working(&each.runner.store, |_| false, but))
            .sum();
        working(&self.flow.store, |id| self.flow.errands.on(id), but) + consoles
    }
}

#[cfg(test)]
mod tests;
