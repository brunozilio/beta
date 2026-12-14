use crate::dialog::Dialog;

#[derive(Debug, Default)]
pub(super) struct Closed {
    any: bool,
    left: Vec<Place>,
}

#[derive(Debug)]
struct Place {
    title: String,
    count: usize,
    choice: usize,
}

impl Closed {
    pub(super) fn any(&self) -> bool {
        self.any
    }

    pub(super) fn remember(&mut self, dialog: Option<&Dialog>) {
        self.any = true;
        let Some(dialog) = dialog else {
            return;
        };
        let Some(&choice) = dialog.visible().get(dialog.selected) else {
            return;
        };
        self.left.retain(|place| place.title != dialog.title);
        self.left.push(Place {
            title: dialog.title.clone(),
            count: dialog.choices.len(),
            choice,
        });
    }

    pub(super) fn restore(&self, dialog: &mut Dialog) {
        let count = dialog.choices.len();
        let mut left = self.left.iter();
        if let Some(place) = left.find(|place| place.title == dialog.title && place.count == count)
        {
            dialog.selected = place.choice;
        }
    }

    pub(super) fn forget(&mut self) {
        self.any = false;
        self.left.clear();
    }
}

#[cfg(test)]
mod tests;
