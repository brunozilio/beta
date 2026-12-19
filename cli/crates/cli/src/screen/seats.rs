use super::{Screen, Ui, lock};
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl<W: Write + Send + 'static> Screen<W> {
    pub fn here(&self, who: Option<u64>) -> bool {
        let seated = |phone| {
            self.mirrors
                .find(phone)
                .is_some_and(|each| each.seat.is_some())
        };
        who.is_none_or(seated)
    }

    pub fn holds(&self, who: Option<u64>) -> bool {
        let held = |phone| {
            let found = self.mirrors.find(phone).and_then(|each| each.seat);
            found.is_some_and(|seat| seat.holds)
        };
        who.is_none_or(held)
    }

    pub fn held(&self) -> bool {
        let mirrors = self.mirrors.ready();
        let mut seats = mirrors.iter().filter_map(|each| each.seat.as_ref());
        seats.any(|seat| seat.holds)
    }

    pub fn commander(&self) -> Option<u64> {
        *lock(&self.commanding)
    }

    pub(super) fn commanded_here(&self) -> bool {
        self.here(*lock(&self.commanding))
    }

    pub(super) fn private(&self) -> Ui<W> {
        let commanding = *lock(&self.commanding);
        if commanding.is_some() && self.here(commanding) {
            return self.view(commanding);
        }
        if lock(&self.ui).interactive() {
            return Arc::clone(&self.ui);
        }
        let mirrors = self.mirrors.ready().into_iter();
        let seated = mirrors
            .filter(|each| !each.gone.load(Ordering::SeqCst))
            .find(|each| each.seat.is_some());
        seated.map_or_else(|| Arc::clone(&self.ui), |each| each.ui)
    }

    pub fn attached(&self) -> bool {
        lock(&self.ui).interactive() || self.held()
    }
}

#[cfg(test)]
mod tests;
