const LINE: usize = 60;
const TYPED: usize = 80;
const LONGEST: usize = 200;
const WORDS: usize = 3;
const LONG: &str = "keep the title within 200 characters; write the rest as a message";

#[derive(Debug, PartialEq)]
pub struct Named {
    pub title: String,
    pub description: String,
}

pub fn flat(text: &str) -> String {
    let plain = |each: char| if each.is_control() { ' ' } else { each };
    let plain: String = text.chars().map(plain).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn clipped(text: &str, longest: usize) -> String {
    let line = flat(text);
    if line.chars().count() <= longest {
        return line;
    }
    let room = longest.saturating_sub(1);
    let kept: String = line.chars().take(room).collect();
    let whole = line.chars().nth(room) == Some(' ');
    let kept = match kept.rfind(' ').filter(|_| !whole) {
        Some(at) => &kept[..at],
        None => &kept,
    };
    let ends = |each: char| each.is_whitespace() || ",;:.-".contains(each);
    format!("{}…", kept.trim_end_matches(ends))
}

fn sentence(line: &str) -> &str {
    for (at, each) in line.char_indices() {
        let next = at + each.len_utf8();
        let ends = ".!?".contains(each) && line[next..].starts_with(' ');
        if ends && line[..at].split(' ').count() >= WORDS {
            return line[..next].trim_end_matches('.');
        }
    }
    line.strip_suffix('.').unwrap_or(line)
}

pub fn provisional(text: &str) -> String {
    let marks = |each: char| each.is_whitespace() || "#>*-".contains(each);
    let mut lines = text.lines().map(|line| line.trim_start_matches(marks));
    let first = lines.find(|line| !line.trim().is_empty());
    clipped(sentence(&flat(first.unwrap_or(text))), LINE)
}

pub fn named(first: &str, rest: &str) -> Named {
    let described = !rest.trim().is_empty();
    let line = flat(first);
    let longest = if described { TYPED } else { LINE };
    if line.chars().count() <= longest && !first.trim().contains('\n') {
        return Named {
            title: line,
            description: rest.trim().to_string(),
        };
    }
    let whole = match described {
        true => format!("{first}\n{rest}"),
        false => first.to_string(),
    };
    Named {
        title: provisional(&whole),
        description: whole.trim().to_string(),
    }
}

pub fn edited(given: &str) -> Result<String, String> {
    let line = flat(given);
    match line.chars().count() > LONGEST {
        true => Err(LONG.to_string()),
        false => Ok(line),
    }
}

#[cfg(test)]
mod tests;
