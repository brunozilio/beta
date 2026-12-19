use ui::theme;

const LABEL: usize = 12;
const EDGES: usize = 6;

pub fn body(fields: &[(&str, String)], columns: usize) -> Vec<String> {
    let longest = fields.iter().map(|(name, _)| name.chars().count() + 2);
    let width = longest.max().unwrap_or_default().max(LABEL);
    let room = columns.saturating_sub(width + EDGES).max(width);
    let mut lines = vec![String::new()];
    for (name, value) in fields {
        for (at, row) in theme::wrap(value, room).into_iter().enumerate() {
            let label = if at == 0 {
                format!("{name}:")
            } else {
                String::new()
            };
            lines.push(format!("{label:<width$}{row}"));
        }
    }
    lines
}

#[cfg(test)]
mod tests;
