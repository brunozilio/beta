use json::Value;

#[derive(Clone)]
pub(crate) enum Step {
    Key(String),
    Last,
}

fn child<'a>(table: &'a mut Value, key: &str) -> Result<&'a mut Value, String> {
    let Value::Object(fields) = table else {
        return Err(format!(
            "`{key}` is set inside something that is not a table"
        ));
    };
    let at = match fields.iter().position(|(name, _)| name == key) {
        Some(at) => at,
        None => {
            fields.push((key.to_string(), Value::Object(Vec::new())));
            fields.len() - 1
        }
    };
    fields
        .get_mut(at)
        .map(|(_, value)| value)
        .ok_or_else(|| key.to_string())
}

pub(crate) fn walk<'a>(root: &'a mut Value, path: &[Step]) -> Result<&'a mut Value, String> {
    let mut here = root;
    for step in path {
        here = match step {
            Step::Key(key) => child(here, key)?,
            Step::Last => match here {
                Value::Array(items) => items.last_mut().ok_or("an empty list of tables")?,
                _ => return Err("a `[[name]]` table shares its name with a setting".to_string()),
            },
        };
    }
    Ok(here)
}

pub(crate) fn set(table: &mut Value, key: &[String], value: Value) -> Result<(), String> {
    let Some((last, parents)) = key.split_last() else {
        return Err("a name is missing".to_string());
    };
    let mut here = table;
    for parent in parents {
        here = child(here, parent)?;
    }
    let Value::Object(fields) = here else {
        return Err(format!(
            "`{last}` is set inside something that is not a table"
        ));
    };
    if fields.iter().any(|(name, _)| name == last) {
        return Err(format!("`{last}` is set twice"));
    }
    fields.push((last.clone(), value));
    Ok(())
}
