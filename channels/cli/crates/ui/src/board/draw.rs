use super::{Board, Job, Pick};
use crate::live::{Live, Run};
use crate::theme::{self, POINTER, Theme};
use words::tr;

const DOT: &str = "●";
const CHROME: usize = 6;
const MARGIN: usize = 2;

pub struct View<'a> {
    pub theme: &'a Theme,
    pub columns: usize,
    pub height: usize,
    pub jobs: &'a [Job],
    pub live: &'a Live,
    pub log: &'a str,
    pub notice: Option<&'a str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Shells,
    Agents,
    Earlier,
}

enum Found<'a> {
    Job(&'a Job),
    Run(&'a Run),
}

type Rows = (Vec<String>, Vec<Option<usize>>);

impl View<'_> {
    fn job(&self, id: &str) -> Option<&Job> {
        self.jobs.iter().find(|job| job.id == id)
    }

    fn found(&self, pick: &Pick) -> Option<Found<'_>> {
        match pick {
            Pick::Shell(id) => self.job(id).map(Found::Job),
            Pick::Agent(serial) => self.live.find(*serial).map(Found::Run),
        }
    }

    fn room(&self) -> usize {
        self.height.saturating_sub(CHROME).max(1)
    }

    fn width(&self) -> usize {
        self.columns.saturating_sub(MARGIN).max(1)
    }

    fn rule(&self) -> String {
        self.theme.dim(&"─".repeat(self.columns.saturating_sub(1)))
    }

    fn keys(&self, keys: &str) -> String {
        self.theme.dim(self.notice.unwrap_or(keys))
    }

    fn running(&self) -> usize {
        let jobs = self.jobs.iter().filter(|job| job.running).count();
        let runs = self.live.runs().iter();
        jobs + runs.filter(|run| run.running() && run.detached).count()
    }
}

impl Board {
    pub fn lines(&self, view: &View, items: &[Pick]) -> Rows {
        match self.open.as_deref().and_then(|id| view.job(id)) {
            Some(job) => {
                let lines = self.detail(view, job);
                let rows = vec![None; lines.len()];
                (lines, rows)
            }
            None => self.list(view, items),
        }
    }

    pub fn most(&self, view: &View) -> usize {
        let open = self.open.as_deref().and_then(|id| view.job(id));
        open.map_or(0, |_| log(view).len().saturating_sub(view.room()))
    }

    fn list(&self, view: &View, items: &[Pick]) -> Rows {
        let theme = view.theme;
        let mut rows = section_rows(view, items, self.selected);
        let earlier = items
            .iter()
            .filter(|pick| section(view, pick) == Some(Section::Earlier))
            .count();
        if earlier == 0 {
            rows.push((String::new(), None));
            rows.push((format!("  {} (0)", earlier_title()), None));
        }
        let selected = rows
            .iter()
            .position(|(_, at)| *at == Some(self.selected))
            .unwrap_or(0);
        let window = theme::window_around(rows.len(), selected, view.room());
        let count = match view.running() {
            1 => tr!("1 background task").to_string(),
            running => tr!("{} background tasks", running),
        };
        let mut lines = vec![
            view.rule(),
            theme.bold(tr!("Background")),
            theme.dim(&count),
            String::new(),
        ];
        let mut map = vec![None; lines.len()];
        for (line, at) in &rows[window] {
            lines.push(line.clone());
            map.push(*at);
        }
        lines.extend([
            String::new(),
            view.keys(tr!(
                "↑/↓ to navigate · x to stop · enter to view · esc to close"
            )),
        ]);
        map.extend([None, None]);
        (lines, map)
    }

    fn detail(&self, view: &View, job: &Job) -> Vec<String> {
        let theme = view.theme;
        let body = log(view);
        let room = view.room();
        let end = body.len() - self.scroll.min(body.len().saturating_sub(room));
        let mut lines = vec![
            view.rule(),
            theme::fit(&theme.bold(&job.command), view.width()),
            theme.dim(&format!("{} · {}", job.id, job.state)),
            String::new(),
        ];
        lines.extend(body[end.saturating_sub(room)..end].iter().cloned());
        let keys = if job.running {
            tr!("↑/↓ to scroll · x to stop · esc to go back")
        } else {
            tr!("↑/↓ to scroll · esc to go back")
        };
        lines.extend([String::new(), view.keys(keys)]);
        lines
    }
}

fn section(view: &View, pick: &Pick) -> Option<Section> {
    Some(match view.found(pick)? {
        Found::Job(job) if job.running && job.agent => Section::Agents,
        Found::Job(job) if job.running => Section::Shells,
        Found::Run(run) if run.running() => Section::Agents,
        Found::Job(_) | Found::Run(_) => Section::Earlier,
    })
}

fn heading(view: &View, group: Section, items: &[Pick]) -> String {
    let title = match group {
        Section::Shells => tr!("Shells").to_string(),
        Section::Agents => tr!("Background agents").to_string(),
        Section::Earlier => {
            let count = items
                .iter()
                .filter(|pick| section(view, pick) == Some(Section::Earlier))
                .count();
            return format!("  {} ({count})", earlier_title());
        }
    };
    format!("  {}", view.theme.bold(&title))
}

fn section_rows(view: &View, items: &[Pick], selected: usize) -> Vec<(String, Option<usize>)> {
    let mut rows: Vec<(String, Option<usize>)> = Vec::new();
    let mut current = None;
    for (at, pick) in items.iter().enumerate() {
        let (Some(found), Some(group)) = (view.found(pick), section(view, pick)) else {
            continue;
        };
        if current != Some(group) {
            if current.is_some() {
                rows.push((String::new(), None));
            }
            current = Some(group);
            rows.push((heading(view, group, items), None));
        }
        rows.push((row(view, &found, at == selected), Some(at)));
    }
    rows
}

fn row(view: &View, found: &Found, selected: bool) -> String {
    let theme = view.theme;
    let (name, state, running) = match found {
        Found::Job(job) => (
            job.command.replace('\n', " "),
            job.state.clone(),
            job.running,
        ),
        Found::Run(run) => (run.label.clone(), status(run), run.running()),
    };
    let width = view.width().saturating_sub(4);
    let state_width = theme::width(&state) + 2;
    let name = theme::clip(&name, width.saturating_sub(state_width).max(1));
    let line = theme::spread(&format!("{DOT} {name}"), &state, width);
    match (selected, running) {
        (true, _) => theme.accent(&theme.bold(&format!("{POINTER} {line}"))),
        (false, true) => format!("  {line}"),
        (false, false) => format!("  {}", theme.dim(&line)),
    }
}

fn status(run: &Run) -> String {
    run.ended.map_or_else(
        || tr!("running").to_string(),
        |(end, _)| end.word().to_lowercase(),
    )
}

fn earlier_title() -> &'static str {
    tr!("Earlier in this session")
}

fn log(view: &View) -> Vec<String> {
    if view.log.trim().is_empty() {
        return vec![view.theme.dim(tr!("(no output yet)"))];
    }
    view.log
        .trim_end()
        .split('\n')
        .flat_map(|line| theme::wrap(line, view.width()))
        .collect()
}

#[cfg(test)]
mod tests;
