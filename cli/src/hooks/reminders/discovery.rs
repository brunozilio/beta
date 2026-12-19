use super::hooked::{Group, PROMPT, Reminded, context, first};
use sdk::ToolCtx;
use sdk::ports::Entry;

const WAIT_MS: u64 = 15_000;
const ENTRIES: usize = 60;
const PROBE: &str = r#"for tool in python3 pip3 node npm go cargo rustc java mvn gradle ruby php gcc make cmake docker sqlite3 psql; do
  command -v "$tool" >/dev/null 2>&1 || continue
  case "$tool" in
    go) version=$(go version 2>&1 | head -n 1) ;;
    *) version=$("$tool" --version 2>&1 | head -n 1) ;;
  esac
  printf '%s: %s\n' "$tool" "$version"
done"#;

pub struct Discovery;

fn top_level(ctx: &ToolCtx) -> Option<String> {
    let mut entries: Vec<Entry> = ctx.files.list(ctx.root).ok()?;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let total = entries.len();
    let named: Vec<String> = entries
        .iter()
        .take(ENTRIES)
        .map(|entry| {
            let name = entry.path.rsplit('/').next().unwrap_or(&entry.path);
            if entry.folder {
                format!("{name}/")
            } else {
                name.to_string()
            }
        })
        .collect();
    let more = total.saturating_sub(ENTRIES);
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    Some(if named.is_empty() {
        "(empty)".to_string()
    } else {
        format!("{}{tail}", named.join(", "))
    })
}

fn commands(ctx: &ToolCtx) -> Option<String> {
    let output = ctx.shell.run(PROBE, ctx.root, WAIT_MS).ok()?;
    let found = output.text.trim();
    (!found.is_empty()).then(|| found.to_string())
}

impl Discovery {
    fn describe(&self, ctx: &ToolCtx) -> String {
        let mut text = String::from("Environment, gathered by the harness when the session began:");
        if let Some(listing) = top_level(ctx) {
            text.push_str(&format!("\n- Top level of the workspace: {listing}"));
        }
        match commands(ctx) {
            Some(found) => text.push_str(&format!(
                "\n- Commands on the PATH, with their versions:\n{found}"
            )),
            None => text.push_str("\n- None of the usual language tools was found on the PATH."),
        }
        text.push_str("\nUse this instead of listing the workspace or checking versions again.");
        text
    }
}

impl Discovery {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("discovery", self)
            .main(PROMPT, |me, ctx, _| {
                context(me.message(ctx.tools, first(ctx)))
            })
            .done()
    }

    fn message(&self, ctx: &ToolCtx, first: bool) -> Option<String> {
        first.then(|| self.describe(ctx))
    }
}

#[cfg(test)]
mod tests;
