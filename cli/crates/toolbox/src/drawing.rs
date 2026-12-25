use crate::preview::{LARGEST, checked, piece_without_meta, without_meta};
use json::Value;

pub const TOOL: &str = "DrawScreen";
pub const DECISIONS: usize = 6;
pub const OPTIONS: usize = 3;
pub const WIDE: (usize, usize) = (320, 1600);
pub const TALL: (usize, usize) = (200, 2400);
const NAME: usize = 32;

type Seen<'a> = &'a dyn Fn(&str) -> Result<(), String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Idea {
    pub name: String,
    pub html: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub name: String,
    pub options: Vec<Idea>,
}

impl Decision {
    pub fn open(&self) -> bool {
        self.options.len() > 1
    }

    fn html(&self, pick: Option<&usize>) -> &str {
        let pick = pick.and_then(|pick| self.options.get(*pick));
        pick.or(self.options.first()).map_or("", |idea| &idea.html)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    pub screen: String,
    pub width: usize,
    pub height: usize,
    pub decisions: Vec<Decision>,
}

pub(crate) fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value
        .get(name)
        .and_then(Value::as_array)
        .unwrap_or_default()
}

pub(crate) fn named(value: &Value) -> Result<String, String> {
    let name = text(value, "name").trim();
    let plain = !name.contains(['\n', '{', '}', '<', '>', ':']);
    match !name.is_empty() && name.chars().count() <= NAME && plain {
        true => Ok(name.to_string()),
        false => Err(format!(
            "every decision and option needs a short name, up to {NAME} characters on one line, without a colon, braces or angle brackets"
        )),
    }
}

pub(crate) fn apart<'a>(names: impl Iterator<Item = &'a str>) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if seen.contains(&name) {
            return Err(format!("two of them are named {name}; name each apart"));
        }
        seen.push(name);
    }
    Ok(())
}

pub(crate) fn side(
    value: &Value,
    name: &str,
    (least, most): (usize, usize),
) -> Result<usize, String> {
    let given = value.get(name).and_then(Value::as_f64);
    let fits = given
        .map(|given| given as usize)
        .filter(|given| (least..=most).contains(given));
    fits.ok_or_else(|| format!("{name} is the size of the screen, {least} to {most} pixels"))
}

fn idea(value: &Value) -> Result<Idea, String> {
    let name = named(value)?;
    let html = text(value, "html").to_string();
    Ok(Idea { name, html })
}

fn decision(value: &Value) -> Result<Decision, String> {
    let name = named(value)?;
    let options = list(value, "options");
    if options.is_empty() || options.len() > OPTIONS {
        return Err(format!("{name} takes one to {OPTIONS} options"));
    }
    let options: Vec<Idea> = options.iter().map(idea).collect::<Result<_, _>>()?;
    apart(options.iter().map(|option| option.name.as_str()))?;
    Ok(Decision { name, options })
}

pub fn read(value: &Value) -> Result<Drawing, String> {
    let given = list(value, "decisions");
    if given.is_empty() || given.len() > DECISIONS {
        return Err(format!("pass one to {DECISIONS} decisions"));
    }
    let decisions: Vec<Decision> = given.iter().map(decision).collect::<Result<_, _>>()?;
    apart(decisions.iter().map(|decision| decision.name.as_str()))?;
    let written = Drawing {
        screen: text(value, "screen").to_string(),
        width: side(value, "width", WIDE)?,
        height: side(value, "height", TALL)?,
        decisions,
    };
    let drawing = written.without_meta();
    drawing.whole()?;
    if drawing != written {
        written.each_page(&|page| checked(&without_meta(page)).map(drop))?;
    }
    Ok(drawing)
}

fn grown(screen: &str, (decisions, most): (&[Decision], usize), seen: Seen) -> Result<(), String> {
    let Some((decision, rest)) = decisions.split_first() else {
        return seen(screen);
    };
    let slot = slot(&decision.name);
    let slots = screen.matches(&slot).count();
    for Idea { html, .. } in &decision.options {
        within(screen.len() - slots * slot.len() + slots * html.len(), most)?;
        grown(&screen.replace(&slot, html), (rest, most), seen)?;
    }
    Ok(())
}

fn within(size: usize, most: usize) -> Result<(), String> {
    match size <= most {
        true => Ok(()),
        false => Err(format!(
            "the drawing is over {LARGEST} bytes; share the styles in screen and keep each option to its own part"
        )),
    }
}

fn slot(name: &str) -> String {
    format!("{{{{{name}}}}}")
}

pub(crate) fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields.into_iter();
    Value::Object(
        owned
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    )
}

pub(crate) fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

impl Drawing {
    fn whole(&self) -> Result<(), String> {
        let mut size = 0;
        for idea in self.decisions.iter().flat_map(|each| &each.options) {
            checked(&idea.html).map_err(|why| format!("{}: {why}", idea.name))?;
            size += idea.html.len();
        }
        checked(&self.screen).map_err(|why| format!("screen: {why}"))?;
        within(size + self.screen.len(), LARGEST)?;
        for decision in &self.decisions {
            if !self.screen.contains(&slot(&decision.name)) {
                return Err(format!(
                    "screen has no {} where the options of that decision go",
                    slot(&decision.name)
                ));
            }
        }
        self.each_page(&|page| checked(page).map(drop))
    }

    fn each_page(&self, seen: Seen) -> Result<(), String> {
        let slots = self.decisions.iter().map(|each| slot(&each.name).len());
        let most = LARGEST * slots.max().unwrap_or(1);
        grown(&self.screen, (&self.decisions, most), seen)
    }

    fn without_meta(&self) -> Drawing {
        let idea = |idea: &Idea| Idea {
            name: idea.name.clone(),
            html: piece_without_meta(&idea.html),
        };
        let decision = |each: &Decision| Decision {
            name: each.name.clone(),
            options: each.options.iter().map(idea).collect(),
        };
        Drawing {
            screen: without_meta(&self.screen),
            decisions: self.decisions.iter().map(decision).collect(),
            ..*self
        }
    }

    pub fn composed(&self, picks: &[usize]) -> String {
        let mut screen = self.screen.clone();
        for (at, decision) in self.decisions.iter().enumerate() {
            screen = screen.replace(&slot(&decision.name), decision.html(picks.get(at)));
        }
        screen
    }

    pub fn carrying(mut self, before: &Drawing) -> Drawing {
        for decision in self.decisions.iter_mut().filter(|each| !each.open()) {
            let same = |each: &&Decision| each.name == decision.name;
            let Some(former) = before.decisions.iter().find(same) else {
                continue;
            };
            let kept = decision.options.first().map(|idea| idea.name.clone());
            let other = |idea: &&Idea| Some(&idea.name) != kept.as_ref();
            let others: Vec<Idea> = former.options.iter().filter(other).cloned().collect();
            decision.options.extend(others);
            decision.options.truncate(OPTIONS);
        }
        self
    }

    pub fn value(&self) -> Value {
        let number = |size: usize| Value::Number(size as f64);
        let idea = |idea: &Idea| {
            object(vec![
                ("name", string(&idea.name)),
                ("html", string(&idea.html)),
            ])
        };
        let decision = |each: &Decision| {
            let options = each.options.iter().map(idea).collect();
            object(vec![
                ("name", string(&each.name)),
                ("options", Value::Array(options)),
            ])
        };
        let decisions = self.decisions.iter().map(decision).collect();
        object(vec![
            ("screen", string(&self.screen)),
            ("width", number(self.width)),
            ("height", number(self.height)),
            ("decisions", Value::Array(decisions)),
        ])
    }
}

#[cfg(test)]
mod tests;
