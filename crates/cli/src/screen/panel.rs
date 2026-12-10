use ui::theme;

const LABEL: usize = 12;
const EDGES: usize = 6;

pub fn body(fields: &[(&str, String)], columns: usize) -> Vec<String> {
    let room = columns.saturating_sub(LABEL + EDGES).max(LABEL);
    let mut lines = vec![String::new()];
    for (name, value) in fields {
        for (at, row) in theme::wrap(value, room).into_iter().enumerate() {
            let label = if at == 0 {
                format!("{name}:")
            } else {
                String::new()
            };
            lines.push(format!("{label:<LABEL$}{row}"));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_field_is_labelled_once_and_a_long_value_wraps_under_its_label() {
        let fields = [
            ("Status", "✓ connected".to_string()),
            ("About", "one two three four five six seven".to_string()),
        ];
        let lines = body(&fields, 36);
        assert_eq!(lines[0], "");
        assert_eq!(lines[1], "Status:     ✓ connected");
        assert!(lines[2].starts_with("About:      one"));
        assert!(lines[3].starts_with("            "), "{lines:?}");
        assert!(lines.iter().all(|line| line.chars().count() <= 36 - EDGES));
    }
}
