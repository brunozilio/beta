use crate::xml::{Attribute, Element, Node};
use std::collections::{BTreeMap, BTreeSet};

pub const EXCLUSIVE: &str = "http://www.w3.org/2001/10/xml-exc-c14n#";

pub struct Canonical<'a> {
    pub without: Option<&'a Element>,
    pub inclusive: BTreeSet<String>,
}

fn escaped(text: &str, out: &mut String) {
    for each in text.chars() {
        match each {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            plain => out.push(plain),
        }
    }
}

fn quoted(text: &str, out: &mut String) {
    out.push_str("=\"");
    for each in text.chars() {
        match each {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            plain => out.push(plain),
        }
    }
    out.push('"');
}

type Shown = BTreeMap<String, String>;

impl Canonical<'_> {
    pub fn written(&self, element: &Element) -> String {
        let mut out = String::new();
        self.element(element, &Shown::new(), &mut out);
        out
    }

    fn spaces(&self, element: &Element, shown: &Shown) -> Shown {
        let attributes = element.attributes.iter().map(|each| &each.name.prefix);
        let used = attributes.filter(|prefix| !prefix.is_empty());
        let listed = self.inclusive.iter();
        let listed = listed.filter(|prefix| element.scope.contains_key(*prefix));
        let prefixes: BTreeSet<&String> =
            used.chain([&element.name.prefix]).chain(listed).collect();
        let mut fresh = Shown::new();
        for prefix in prefixes {
            let space = element.scope.get(prefix).cloned().unwrap_or_default();
            let before = shown.get(prefix).cloned().unwrap_or_default();
            if prefix != "xml" && space != before {
                fresh.insert(prefix.clone(), space);
            }
        }
        fresh
    }

    fn element(&self, element: &Element, shown: &Shown, out: &mut String) {
        let tag = element.name.written();
        let fresh = self.spaces(element, shown);
        out.push('<');
        out.push_str(&tag);
        for (prefix, space) in &fresh {
            out.push_str(if prefix.is_empty() {
                " xmlns"
            } else {
                " xmlns:"
            });
            out.push_str(prefix);
            quoted(space, out);
        }
        let mut attributes: Vec<&Attribute> = element.attributes.iter().collect();
        attributes.sort_by_key(|each| (&each.name.space, &each.name.local));
        for each in attributes {
            out.push(' ');
            out.push_str(&each.name.written());
            quoted(&each.value, out);
        }
        out.push('>');
        let mut shown = shown.clone();
        shown.extend(fresh);
        for node in &element.nodes {
            match node {
                Node::Text(text) => escaped(text, out),
                Node::Element(inner) if self.skips(inner) => {}
                Node::Element(inner) => self.element(inner, &shown, out),
            }
        }
        out.push_str(&format!("</{tag}>"));
    }

    fn skips(&self, element: &Element) -> bool {
        self.without
            .is_some_and(|without| std::ptr::eq(without, element))
    }
}

#[cfg(test)]
mod tests;
