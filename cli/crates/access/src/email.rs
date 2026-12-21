const LONGEST: usize = 254;
const LONGEST_LOCAL: usize = 64;
const WRONG: &str = "write an email such as ana@example.com, or leave it empty";

fn label(part: &str) -> bool {
    let plain = |letter: char| letter.is_alphanumeric() || letter == '-';
    !part.is_empty() && part.chars().all(plain) && !part.starts_with('-') && !part.ends_with('-')
}

fn local(part: &str) -> bool {
    let plain = |letter: char| letter.is_alphanumeric() || "!#$%&'*+-/=?^_`{|}~.".contains(letter);
    let dotted = part.starts_with('.') || part.ends_with('.') || part.contains("..");
    !part.is_empty() && part.chars().count() <= LONGEST_LOCAL && part.chars().all(plain) && !dotted
}

pub fn email(given: &str) -> Result<String, String> {
    let given = given.trim();
    if given.is_empty() {
        return Ok(String::new());
    }
    let Some((name, domain)) = given.split_once('@') else {
        return Err(WRONG.to_string());
    };
    let labels: Vec<&str> = domain.split('.').collect();
    let fits = given.chars().count() <= LONGEST && labels.len() > 1;
    match fits && local(name) && labels.iter().all(|each| label(each)) {
        true => Ok(given.to_string()),
        false => Err(WRONG.to_string()),
    }
}

#[cfg(test)]
mod tests;
