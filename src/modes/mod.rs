mod accept_edits;
mod bypass;
mod default;
mod plan;

use sdk::Mode;

pub fn all() -> Vec<Box<dyn Mode>> {
    vec![
        Box::new(default::Default),
        Box::new(accept_edits::AcceptEdits),
        Box::new(plan::Plan),
        Box::new(bypass::Bypass),
    ]
}

#[cfg(test)]
mod tests {
    use super::all;

    #[test]
    fn modes_come_in_cycling_order_with_unique_names() {
        let names: Vec<&str> = all().iter().map(|mode| mode.name()).collect();
        assert_eq!(names, vec!["default", "accept_edits", "plan", "bypass"]);
    }

    #[test]
    fn every_mode_but_the_default_names_itself_in_the_footer() {
        let empty: Vec<bool> = all().iter().map(|mode| mode.footer().is_empty()).collect();
        assert_eq!(empty, vec![true, false, false, false]);
    }
}
