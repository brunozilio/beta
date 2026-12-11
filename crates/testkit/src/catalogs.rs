use json::Value;

fn english(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text
        .lines()
        .map(|line| line.split('\t').next().unwrap_or(""))
        .collect();
    lines.sort_unstable();
    lines
}

fn texts<'a>(entry: &'a Value, key: &str, fields: &[&str]) -> Vec<&'a str> {
    let list = entry.get(key).and_then(Value::as_array);
    let each = list.into_iter().flatten();
    each.flat_map(|item| fields.iter().filter_map(|field| item.get(field)?.as_str()))
        .filter(|text| !text.is_empty())
        .collect()
}

fn shown<'a>(connectors: &'a [Value], watches: &'a [Value]) -> Vec<&'a str> {
    let mut found = Vec::new();
    for service in connectors {
        found.extend(texts(service, "asks", &["header", "title"]));
        found.extend(texts(service, "probes", &["refused"]));
        let labels = ["signin_label", "token_label"].map(|key| service.get(key)?.as_str());
        found.extend(labels.into_iter().flatten());
    }
    found.extend(
        watches
            .iter()
            .filter_map(|each| each.get("label")?.as_str()),
    );
    found
}

pub fn untranslated(
    connectors: &[Value],
    watches: &[Value],
    words: &[(String, String)],
    known: &[&str],
) -> Vec<String> {
    let Some((_, first)) = words.first() else {
        return vec!["no language".to_string()];
    };
    let first = english(first);
    let mut gaps = Vec::new();
    for (language, text) in words {
        if !text.lines().all(|line| line.matches('\t').count() == 1) {
            gaps.push(format!("{language}: a line is not english<TAB>translation"));
        }
        if english(text) != first {
            gaps.push(format!("{language}: not the lines the others hold"));
        }
    }
    let missing = shown(connectors, watches).into_iter();
    let missing = missing.filter(|text| !first.contains(text) && !known.contains(text));
    gaps.extend(missing.map(|text| format!("no translation: {text}")));
    gaps
}

#[cfg(test)]
mod tests {
    use super::untranslated;

    fn words(portuguese: &str, spanish: &str) -> Vec<(String, String)> {
        vec![
            ("portuguese".to_string(), portuguese.to_string()),
            ("spanish".to_string(), spanish.to_string()),
        ]
    }

    #[test]
    fn a_text_the_service_shows_without_a_line_is_named() {
        let service = json::parse(
            r#"{"asks":[{"header":"Token","title":"Your token"}],"token_label":"Use a token"}"#,
        )
        .unwrap();
        let watch = json::parse(r#"{"label":"Watch alerts"}"#).unwrap();
        let given = words(
            "Token\tChave\nYour token\tSua chave\n",
            "Token\tClave\nYour token\tTu clave\n",
        );
        let gaps = untranslated(&[service], &[watch], &given, &["Use a token"]);
        assert_eq!(gaps, ["no translation: Watch alerts"]);
    }

    #[test]
    fn languages_that_differ_or_break_a_line_are_named() {
        let given = words("One\tUm\n", "One\nTwo\tDos\n");
        let gaps = untranslated(&[], &[], &given, &[]);
        assert_eq!(
            gaps,
            [
                "spanish: a line is not english<TAB>translation",
                "spanish: not the lines the others hold"
            ]
        );
    }
}
