use super::{Name, Scope, XML, XMLNS};
use std::collections::BTreeMap;
use std::sync::Arc;

const SPACES: usize = 64;

pub(super) struct Raw {
    pub name: String,
    pub value: String,
}

pub(super) fn allowed(each: char) -> bool {
    matches!(each, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

fn starts(each: char) -> bool {
    each == '_' || each.is_alphabetic()
}

pub(super) fn goes_on(each: char) -> bool {
    starts(each) || each.is_numeric() || matches!(each, '-' | '.' | ':' | '\u{b7}')
}

pub(super) fn blank(each: char) -> bool {
    matches!(each, ' ' | '\t' | '\n')
}

fn parted(name: &str) -> Result<(&str, &str), String> {
    let (prefix, local) = name.split_once(':').unwrap_or(("", name));
    let whole = |part: &str| part.starts_with(starts) && !part.contains(':');
    let right = whole(local) && (whole(prefix) || !name.contains(':'));
    right
        .then_some((prefix, local))
        .ok_or_else(|| format!("{name} is not an XML name"))
}

fn reference(entity: &str) -> Result<char, String> {
    let unknown = || format!("the XML uses &{entity};, which is not allowed");
    let number = |text: &str, base: u32| {
        let whole = !text.is_empty() && text.chars().all(|each| each.is_digit(base));
        let code = u32::from_str_radix(text, base).ok().filter(|_| whole);
        code.and_then(char::from_u32).filter(|each| allowed(*each))
    };
    match entity {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => match entity.strip_prefix("#x") {
            Some(hex) => number(hex, 16),
            None => entity.strip_prefix('#').and_then(|text| number(text, 10)),
        }
        .ok_or_else(unknown),
    }
}

pub(super) fn unescaped(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];
        let end = tail.find(';').ok_or("the XML has a & on its own")?;
        out.push(reference(&tail[..end])?);
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

pub(super) fn widened(scope: &Scope, raw: &[Raw]) -> Result<Scope, String> {
    let mut wider: Option<BTreeMap<String, String>> = None;
    for Raw { name, value } in raw {
        let prefix = match name.strip_prefix("xmlns") {
            Some("") => "",
            Some(rest) if rest.starts_with(':') => parted(name)?.1,
            _ => continue,
        };
        let reserved = prefix == "xml" || prefix == "xmlns" || value == XML || value == XMLNS;
        if reserved || (value.is_empty() && !prefix.is_empty()) {
            return Err(format!("the XML gives {name} a reserved meaning"));
        }
        let wider = wider.get_or_insert_with(|| scope.as_ref().clone());
        wider.insert(prefix.to_string(), value.clone());
        if wider.len() > SPACES {
            return Err("the XML has too many namespaces".to_string());
        }
    }
    Ok(wider.map_or_else(|| Arc::clone(scope), Arc::new))
}

pub(super) fn resolved(name: &str, scope: &Scope, element: bool) -> Result<Name, String> {
    let (prefix, local) = parted(name)?;
    let space = match prefix {
        "" if !element => Some(String::new()),
        "" => Some(scope.get("").cloned().unwrap_or_default()),
        prefix => scope.get(prefix).cloned(),
    };
    Ok(Name {
        prefix: prefix.to_string(),
        local: local.to_string(),
        space: space.ok_or_else(|| format!("the XML does not say what {prefix} means"))?,
    })
}
