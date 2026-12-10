use super::{Board, Job, Pick};
use crate::live::{Entry, Live, Run};
use crate::theme::{self, BULLET, POINTER, Theme};

const TITLE: &str = "Background tasks";
const LIST_KEYS: &str = "↑↓ select · enter or click to view · x stop · esc close";
const RUNNING_KEYS: &str = "← back · ↑↓ scroll · x stop · esc back";
const ENDED_KEYS: &str = "← back · ↑↓ scroll · esc back";
const NO_OUTPUT: &str = "(no output yet)";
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

enum Opened<'a> {
    Shell(&'a Job),
    Agent(&'a Run),
}

impl View<'_> {
    fn opened(&self, pick: &Pick) -> Option<Opened<'_>> {
        match pick {
            Pick::Shell(id) => self
                .jobs
                .iter()
                .find(|job| &job.id == id)
                .map(Opened::Shell),
            Pick::Agent(serial) => self.live.find(*serial).map(Opened::Agent),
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
}

impl Board {
    pub fn lines(&self, view: &View, items: &[Pick]) -> (Vec<String>, Vec<Option<usize>>) {
        let opened = self.open.as_ref().and_then(|pick| view.opened(pick));
        match opened {
            Some(opened) => {
                let lines = self.detail(view, &opened);
                let rows = vec![None; lines.len()];
                (lines, rows)
            }
            None => self.list(view, items),
        }
    }

    pub fn most(&self, view: &View) -> usize {
        let opened = self.open.as_ref().and_then(|pick| view.opened(pick));
        opened.map_or(0, |opened| {
            body(view, &opened).len().saturating_sub(view.room())
        })
    }

    fn list(&self, view: &View, items: &[Pick]) -> (Vec<String>, Vec<Option<usize>>) {
        let theme = view.theme;
        let mut rows: Vec<(String, Option<usize>)> = Vec::new();
        let mut heading = "";
        for (at, pick) in items.iter().enumerate() {
            let (group, line) = match view.opened(pick) {
                Some(Opened::Shell(job)) => ("Shells", shell_row(job)),
                Some(Opened::Agent(run)) => ("Agents", agent_row(run)),
                None => continue,
            };
            if group != heading {
                heading = group;
                rows.push((theme.dim(group), None));
            }
            let line = theme::clip(&line, view.width().saturating_sub(2));
            let shown = if at == self.selected {
                theme.accent(&theme.bold(&format!("{POINTER} {line}")))
            } else {
                format!("  {line}")
            };
            rows.push((shown, Some(at)));
        }
        let selected = rows
            .iter()
            .position(|(_, at)| *at == Some(self.selected))
            .unwrap_or(0);
        let window = theme::window_around(rows.len(), selected, view.room());
        let running = view.jobs.iter().filter(|job| job.running).count() + view.live.running();
        let count = theme.dim(&format!(" · {running} running"));
        let mut lines = vec![view.rule(), format!("{}{count}", theme.bold(TITLE))];
        let mut map = vec![None, None];
        for (line, at) in &rows[window] {
            lines.push(line.clone());
            map.push(*at);
        }
        lines.extend([String::new(), view.keys(LIST_KEYS)]);
        map.extend([None, None]);
        (lines, map)
    }

    fn detail(&self, view: &View, opened: &Opened) -> Vec<String> {
        let theme = view.theme;
        let (title, about, running) = match opened {
            Opened::Shell(job) => (
                job.command.clone(),
                format!("{} · {}", job.id, job.state),
                job.running,
            ),
            Opened::Agent(run) => (
                format!("{} · {}", run.label, agent_name(run)),
                format!("{} · {}", status(run), run.stats()),
                run.running(),
            ),
        };
        let body = body(view, opened);
        let room = view.room();
        let end = body.len() - self.scroll.min(body.len().saturating_sub(room));
        let mut lines = vec![
            view.rule(),
            theme::fit(&theme.bold(&title), view.width()),
            theme.dim(&about),
            String::new(),
        ];
        lines.extend(body[end.saturating_sub(room)..end].iter().cloned());
        let keys = if running { RUNNING_KEYS } else { ENDED_KEYS };
        lines.extend([String::new(), view.keys(keys)]);
        lines
    }
}

fn shell_row(job: &Job) -> String {
    format!("{} · {}", job.command.replace('\n', " "), job.state)
}

fn agent_row(run: &Run) -> String {
    format!(
        "{} ({}) · {} · {}",
        run.label,
        agent_name(run),
        status(run),
        run.stats()
    )
}

fn agent_name(run: &Run) -> &str {
    if run.agent.is_empty() {
        "agent"
    } else {
        &run.agent
    }
}

fn status(run: &Run) -> String {
    run.ended.map_or_else(
        || "running".to_string(),
        |(end, _)| end.word().to_lowercase(),
    )
}

fn body(view: &View, opened: &Opened) -> Vec<String> {
    match opened {
        Opened::Shell(_) if view.log.trim().is_empty() => vec![view.theme.dim(NO_OUTPUT)],
        Opened::Shell(_) => wrapped(view.log.trim_end(), view.width()),
        Opened::Agent(run) => transcript(view, run),
    }
}

fn wrapped(text: &str, columns: usize) -> Vec<String> {
    text.split('\n')
        .flat_map(|line| theme::wrap(line, columns))
        .collect()
}

fn transcript(view: &View, run: &Run) -> Vec<String> {
    let theme = view.theme;
    let columns = view.width();
    let mut out: Vec<String> = wrapped(&format!("> {}", run.prompt.trim()), columns)
        .iter()
        .map(|line| theme.dim(line))
        .collect();
    for entry in &run.entries {
        out.push(String::new());
        match entry {
            Entry::Step(step) => {
                let line = format!("{} {step}", theme.green(BULLET));
                out.extend(wrapped(&line, columns));
            }
            Entry::Text(text) => out.extend(wrapped(text.trim(), columns)),
            Entry::Result { ok, text } => {
                let preview = theme::result_preview(theme, text, !ok, columns);
                let branched = theme::branch(theme, &preview);
                out.extend(branched.split('\n').map(str::to_string));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::End;
    use crate::theme::Level;

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    fn job(running: bool) -> Job {
        Job {
            id: "job-1".to_string(),
            command: "npm start".to_string(),
            state: if running { "running" } else { "stopped" }.to_string(),
            running,
        }
    }

    fn view<'a>(theme: &'a Theme, jobs: &'a [Job], live: &'a Live, log: &'a str) -> View<'a> {
        View {
            theme,
            columns: 60,
            height: 12,
            jobs,
            live,
            log,
            notice: None,
        }
    }

    #[test]
    fn the_list_groups_shells_and_agents_and_maps_each_row_to_its_item() {
        let theme = plain();
        let mut live = Live::default();
        live.start("Look", "explore", "Look", "find it");
        live.finish("Look", End::Done);
        let jobs = [job(true)];
        let shown = view(&theme, &jobs, &live, "");
        let picks = super::super::items(&jobs, &live);
        let (lines, rows) = Board::default().lines(&shown, &picks);
        assert_eq!(lines[1], "Background tasks · 1 running");
        assert_eq!(lines[2], "Shells");
        assert_eq!(lines[3], "❯ npm start · running");
        assert_eq!(lines[4], "Agents");
        assert!(lines[5].starts_with("  Look (explore) · done · 0 tool uses"));
        assert_eq!(rows[3], Some(0));
        assert_eq!(rows[5], Some(1));
        assert_eq!(rows.len(), lines.len());
    }

    #[test]
    fn an_open_shell_shows_the_end_of_its_log_and_scrolls_back() {
        let theme = plain();
        let live = Live::default();
        let jobs = [job(true)];
        let log: String = (1..=20).map(|n| format!("line {n}\n")).collect();
        let shown = view(&theme, &jobs, &live, &log);
        let picks = super::super::items(&jobs, &live);
        let mut board = Board::default();
        board.open_at(0, &picks);
        let (lines, _) = board.lines(&shown, &picks);
        assert_eq!(lines[1], "npm start");
        assert_eq!(lines[2], "job-1 · running");
        assert_eq!(lines[lines.len() - 3], "line 20");
        assert_eq!(board.most(&shown), 14);
        board.scroll = 14;
        let (lines, _) = board.lines(&shown, &picks);
        assert_eq!(lines[4], "line 1");
    }

    #[test]
    fn an_open_agent_shows_its_prompt_steps_text_and_results() {
        let theme = plain();
        let mut live = Live::default();
        live.start("Look", "explore", "Look", "find the proxy");
        live.step("Look", "grep proxy");
        live.result("Look", true, "src/proxy.rs");
        live.said("Look", "It is in src/proxy.rs.");
        let shown = View {
            height: 20,
            ..view(&theme, &[], &live, "")
        };
        let mut board = Board::default();
        board.open_at(0, &[Pick::Agent(1)]);
        let (lines, _) = board.lines(&shown, &[Pick::Agent(1)]);
        let text = lines.join("\n");
        assert!(lines[1].starts_with("Look · explore"));
        assert!(lines[2].starts_with("running · 1 tool use"));
        for part in [
            "> find the proxy",
            "⏺ grep proxy",
            "⎿  src/proxy.rs",
            "It is in src/proxy.rs.",
        ] {
            assert!(text.contains(part), "{part} missing in {text}");
        }
        assert!(text.ends_with(RUNNING_KEYS));
    }
}
