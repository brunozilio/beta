use super::{MOST, Split};

pub(super) type Brace = (usize, Vec<String>);

pub(super) fn spread(word: &str, braces: &[Brace]) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut from = 0;
    for (at, choices) in braces {
        let fixed = &word[from..*at];
        let each = all.iter().flat_map(|lead| {
            let joined = |choice: &String| format!("{lead}{fixed}{choice}");
            choices.iter().map(joined).collect::<Vec<_>>()
        });
        all = each.collect();
        from = *at;
    }
    all.iter()
        .map(|lead| format!("{lead}{}", &word[from..]))
        .collect()
}

impl Split {
    pub(super) fn brace(&mut self) -> Option<()> {
        let at = self.fixed()?;
        let start = self.at;
        while self.peek(0)? != '}' {
            self.at += 1;
        }
        let inside: String = self.chars[start..self.at].iter().collect();
        self.at += 1;
        let plain = |c: char| c.is_ascii_alphanumeric() || "._-/+@,".contains(c);
        if self.words.is_empty() || !inside.chars().all(plain) || inside.contains("..") {
            return None;
        }
        if !inside.contains(',') {
            format!("{{{inside}}}").chars().for_each(|c| self.push(c));
            return Some(());
        }
        let choices = inside.split(',').map(str::to_string).collect();
        self.braces.push((at, choices));
        let count: usize = self.braces.iter().map(|(_, each)| each.len()).product();
        (count <= MOST).then_some(())
    }
}
