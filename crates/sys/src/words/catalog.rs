pub fn parse(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(english, portuguese)| (unescape(english), unescape(portuguese)))
        .collect()
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(each) = chars.next() {
        if each != '\\' {
            out.push(each);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_is_an_english_text_and_its_translation() {
        let parsed = parse("Back\tVoltar\n\nCancel\tCancelar\n");
        assert_eq!(
            parsed,
            vec![
                ("Back".to_string(), "Voltar".to_string()),
                ("Cancel".to_string(), "Cancelar".to_string()),
            ]
        );
    }

    #[test]
    fn escapes_carry_line_breaks_tabs_and_backslashes() {
        let parsed = parse("a\\nb\\tc\\\\d\tx\\ny\n");
        assert_eq!(parsed[0].0, "a\nb\tc\\d");
        assert_eq!(parsed[0].1, "x\ny");
    }
}
