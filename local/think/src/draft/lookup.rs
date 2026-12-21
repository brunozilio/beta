const KEY: usize = 3;
const SHORTEST: usize = 2;
const LONGEST: usize = 15;

pub fn lookup(tokens: &[u32], anchor: u32) -> Vec<u32> {
    let mut text = tokens.to_vec();
    text.push(anchor);
    for size in (SHORTEST..=KEY).rev() {
        if text.len() <= size {
            continue;
        }
        let key = &text[text.len() - size..];
        let found = (0..text.len() - size)
            .rev()
            .find(|start| &text[*start..start + size] == key);
        if let Some(start) = found {
            let from = start + size;
            return text[from..(from + LONGEST).min(text.len())].to_vec();
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests;
