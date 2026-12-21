use sdk::Model;

const FAMILIES: [(&str, &str); 5] = [
    ("claude-fable-", "Most capable, for hard multi-step work"),
    ("claude-mythos-", "Most capable, for hard multi-step work"),
    ("claude-opus-", "Strong all-rounder for everyday changes"),
    ("claude-sonnet-", "Faster, for well-scoped edits"),
    ("claude-haiku-", "Fastest, for small lookups and summaries"),
];

pub fn described(mut model: Model) -> Model {
    let id = model.bare_id();
    let family = FAMILIES.iter().find(|(start, _)| id.starts_with(start));
    model.description = family.map(|(_, about)| (*about).to_string());
    model
}

#[cfg(test)]
mod tests;
