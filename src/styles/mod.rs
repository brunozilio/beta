mod concise;
mod explanatory;
mod learning;
mod proactive;

use sdk::Style;

pub fn all() -> Vec<Box<dyn Style>> {
    vec![
        Box::new(concise::Concise),
        Box::new(proactive::Proactive),
        Box::new(explanatory::Explanatory),
        Box::new(learning::Learning),
    ]
}

#[cfg(test)]
mod tests {
    use super::all;

    #[test]
    fn every_style_has_a_unique_name_a_description_and_instructions() {
        let styles = all();
        let mut names: Vec<&str> = styles.iter().map(|style| style.name()).collect();
        assert_eq!(
            names,
            vec!["concise", "proactive", "explanatory", "learning"]
        );
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), styles.len());
        assert!(styles.iter().all(|style| !style.description().is_empty()));
        assert!(styles.iter().all(|style| style.instructions().len() > 200));
    }

    #[test]
    fn the_terse_and_autonomous_styles_remind_each_turn() {
        let reminding: Vec<&str> = all()
            .iter()
            .filter(|style| !style.reminder().is_empty())
            .map(|style| style.name())
            .collect();
        assert_eq!(reminding, vec!["concise", "proactive"]);
    }
}
