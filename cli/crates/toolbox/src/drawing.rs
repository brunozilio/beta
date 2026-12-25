use crate::preview::{LARGEST, checked, without_meta};
use json::Value;

pub const TOOL: &str = "DrawScreen";
pub const DECISIONS: usize = 6;
pub const OPTIONS: usize = 3;
pub const WIDE: (usize, usize) = (320, 1600);
pub const TALL: (usize, usize) = (200, 2400);
const NAME: usize = 32;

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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    pub screen: String,
    pub width: usize,
    pub height: usize,
    pub decisions: Vec<Decision>,
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or("")
}

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value
        .get(name)
        .and_then(Value::as_array)
        .unwrap_or_default()
}

fn named(value: &Value) -> Result<String, String> {
    let name = text(value, "name").trim();
    let plain = !name.contains(['\n', '{', '}', '<', '>', ':']);
    match !name.is_empty() && name.chars().count() <= NAME && plain {
        true => Ok(name.to_string()),
        false => Err(format!(
            "every decision and option needs a short name, up to {NAME} characters on one line, without a colon, braces or angle brackets"
        )),
    }
}

fn apart<'a>(names: impl Iterator<Item = &'a str>) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if seen.contains(&name) {
            return Err(format!("two of them are named {name}; name each apart"));
        }
        seen.push(name);
    }
    Ok(())
}

fn side(value: &Value, name: &str, (least, most): (usize, usize)) -> Result<usize, String> {
    let given = value.get(name).and_then(Value::as_f64);
    let fits = given
        .map(|given| given as usize)
        .filter(|given| (least..=most).contains(given));
    fits.ok_or_else(|| format!("{name} is the size of the screen, {least} to {most} pixels"))
}

fn idea(value: &Value) -> Result<Idea, String> {
    let name = named(value)?;
    let html = text(value, "html");
    checked(&without_meta(html)).map_err(|why| format!("{name}: {why}"))?;
    let html = html.to_string();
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
    let screen = text(value, "screen");
    checked(&without_meta(screen)).map_err(|why| format!("screen: {why}"))?;
    let written = Drawing {
        screen: screen.to_string(),
        width: side(value, "width", WIDE)?,
        height: side(value, "height", TALL)?,
        decisions,
    };
    let drawing = written.clone().without_meta();
    drawing.whole()?;
    for page in written.pages() {
        checked(&without_meta(&page))?;
    }
    Ok(drawing)
}

fn slot(name: &str) -> String {
    format!("{{{{{name}}}}}")
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields.into_iter();
    Value::Object(
        owned
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    )
}

fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

impl Drawing {
    fn whole(&self) -> Result<(), String> {
        let ideas = self.decisions.iter().flat_map(|each| &each.options);
        let size: usize = ideas.map(|idea| idea.html.len()).sum();
        if size + self.screen.len() > LARGEST {
            return Err(format!(
                "the drawing is over {LARGEST} bytes; share the styles in screen and keep each option to its own part"
            ));
        }
        for decision in &self.decisions {
            if !self.screen.contains(&slot(&decision.name)) {
                return Err(format!(
                    "screen has no {} where the options of that decision go",
                    slot(&decision.name)
                ));
            }
        }
        for page in self.pages() {
            checked(&page)?;
        }
        Ok(())
    }

    fn pages(&self) -> impl Iterator<Item = String> {
        (0..OPTIONS).map(|option| self.composed(&vec![option; self.decisions.len()]))
    }

    fn without_meta(mut self) -> Drawing {
        self.screen = without_meta(&self.screen);
        let options = self.decisions.iter_mut().flat_map(|each| &mut each.options);
        for idea in options {
            idea.html = without_meta(&idea.html);
        }
        self
    }

    pub fn composed(&self, picks: &[usize]) -> String {
        let mut screen = self.screen.clone();
        for (at, decision) in self.decisions.iter().enumerate() {
            let pick = picks.get(at).and_then(|pick| decision.options.get(*pick));
            let html = pick
                .or(decision.options.first())
                .map_or("", |idea| &idea.html);
            screen = screen.replace(&slot(&decision.name), html);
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
