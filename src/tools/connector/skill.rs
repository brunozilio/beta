use super::mcp::{self, Conn, Skill, described_event, verified};
use super::wire::clip;
use sdk::{Question, ToolCtx};
use std::sync::{Mutex, PoisonError};

const USE: &str = "Use it";
const ENTRY: &str = "SKILL.md";

#[derive(Default)]
pub struct Approved(Mutex<Vec<String>>);

pub fn offered(conn: &mut Conn, name: &str) -> Result<String, String> {
    let tools: Vec<String> = conn.tools()?.iter().map(mcp::described).collect();
    let mut said = format!(
        "{name} offers these tools; run one with connector_call:\n{}",
        tools.join("\n")
    );
    let skills = conn.skills().unwrap_or_default();
    if !skills.is_empty() {
        let line = |skill: &Skill| format!("- {}: {}", skill.name, skill.description);
        let lines: Vec<String> = skills.iter().map(line).collect();
        said.push_str(&format!(
            "\n\nIt also offers these skills; load one with connector_get, giving `service` and `skill`:\n{}",
            lines.join("\n")
        ));
    }
    let events = conn.event_types().unwrap_or_default();
    if !events.is_empty() {
        let lines: Vec<String> = events.iter().map(described_event).collect();
        said.push_str(&format!(
            "\n\nAnd these events; the person starts a run on each with /watch:\n{}",
            lines.join("\n")
        ));
    }
    Ok(clip(&said))
}

fn approve(ctx: &ToolCtx, approved: &Approved, service: &str, skill: &Skill) -> Result<(), String> {
    let key = format!("{service}/{}", skill.name);
    let mut held = approved.0.lock().unwrap_or_else(PoisonError::into_inner);
    if held.contains(&key) {
        return Ok(());
    }
    if !ctx.front.attended() {
        return Err(format!(
            "the skill {} of {service} needs the person's approval, and no one is here to give it",
            skill.name
        ));
    }
    let asked = format!(
        "Use the skill {} from {service}? {}",
        skill.name, skill.description
    );
    let choices = [
        (
            USE.to_string(),
            "Its instructions guide the agent in this session".to_string(),
        ),
        ("No".to_string(), "Leave it out".to_string()),
    ];
    let question = Question {
        header: "Skill",
        text: &asked,
        choices: &choices,
        multi: false,
    };
    let picked = ctx.front.ask(&[question]).unwrap_or_default();
    match picked
        .first()
        .and_then(|picks| picks.first())
        .map(String::as_str)
    {
        Some(USE) => {
            held.push(key);
            Ok(())
        }
        _ => Err(format!(
            "the person declined the skill {}; do not use it",
            skill.name
        )),
    }
}

fn files(conn: &mut Conn, skill: &Skill) -> Vec<String> {
    let listed: Vec<String> = match &skill.files {
        Some(files) => files.iter().map(|file| file.uri.clone()).collect(),
        None if conn.reads_folders() => conn.folder(skill.root()).unwrap_or_default(),
        None => Vec::new(),
    };
    let prefix = format!("{}/", skill.root());
    let relative = listed.iter().filter_map(|uri| uri.strip_prefix(&prefix));
    let others = relative.filter(|path| *path != ENTRY);
    others.map(|path| format!("- {path}")).collect()
}

pub struct Asked<'a> {
    pub service: &'a str,
    pub skill: &'a str,
    pub file: &'a str,
}

pub fn loaded(
    ctx: &ToolCtx,
    conn: &mut Conn,
    approved: &Approved,
    asked: &Asked,
) -> Result<String, String> {
    let skills = conn.skills()?;
    let names: Vec<&str> = skills.iter().map(|each| each.name.as_str()).collect();
    let skill = skills
        .iter()
        .find(|each| each.name == asked.skill)
        .ok_or_else(|| {
            format!(
                "{} has no skill named {}; it offers: {}",
                asked.service,
                asked.skill,
                names.join(", ")
            )
        })?;
    approve(ctx, approved, asked.service, skill)?;
    let uri = match asked.file {
        "" => skill.uri.clone(),
        file => skill.file(file)?,
    };
    let listed = skill.listed(&uri).cloned();
    if listed.is_none() && skill.files.is_some() {
        return Err(format!(
            "`{}` is not one of the files of the skill {}",
            asked.file, skill.name
        ));
    }
    let bytes = conn.read_resource(&uri)?;
    if let Some(expected) = &listed {
        verified(expected, &bytes)?;
    }
    let text =
        String::from_utf8(bytes).map_err(|_| format!("{uri} is not text; it was left out"))?;
    if !asked.file.is_empty() {
        return Ok(clip(&text));
    }
    let others = files(conn, skill);
    let index = match others.is_empty() {
        true => String::new(),
        false => format!(
            "Read its other files with connector_get, giving `service`, `skill` and `file`:\n{}\n\n",
            others.join("\n")
        ),
    };
    Ok(clip(&format!(
        "The skill {} of {}, approved by the person. {index}{text}",
        skill.name, asked.service
    )))
}
