use sdk::ToolCtx;

const WAIT_MS: u64 = 60_000;

pub(super) struct Isolated {
    pub(super) folder: String,
    branch: String,
    base: String,
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn ran(ctx: &ToolCtx, command: &str, folder: &str) -> Result<String, String> {
    let output = ctx.shell.run(command, folder, WAIT_MS)?;
    match output.status {
        0 => Ok(output.text.trim().to_string()),
        status => Err(format!(
            "`{command}` exited with status {status}: {}",
            output.text.trim()
        )),
    }
}

pub(super) fn open(ctx: &ToolCtx, id: &str) -> Result<Isolated, String> {
    let base = ran(ctx, "git rev-parse HEAD", ctx.root).map_err(|problem| {
        format!("isolation needs the workspace to be a git repository with a commit ({problem}); run the agent without isolation")
    })?;
    let folder = format!("{}/{}/worktrees/{id}", ctx.root, sys::brand::FOLDER);
    let branch = format!("agent/{id}");
    let command = format!(
        "git worktree add -b {} {} HEAD",
        quoted(&branch),
        quoted(&folder)
    );
    ran(ctx, &command, ctx.root)
        .map_err(|problem| format!("the agent's worktree could not be made ({problem})"))?;
    Ok(Isolated {
        folder,
        branch,
        base,
    })
}

impl Isolated {
    pub(super) fn close(&self, ctx: &ToolCtx) -> String {
        let changed =
            ran(ctx, "git status --porcelain", &self.folder).map_or(true, |text| !text.is_empty());
        let head = ran(ctx, "git rev-parse HEAD", &self.folder).unwrap_or_default();
        if changed || head != self.base {
            return format!(
                "The agent worked in the worktree {} on the branch {}; it is kept for you to review or merge.",
                self.folder, self.branch
            );
        }
        let removed = format!(
            "git worktree remove {} && git branch -D {}",
            quoted(&self.folder),
            quoted(&self.branch)
        );
        match ran(ctx, &removed, ctx.root) {
            Ok(_) => "The agent changed nothing, so its worktree was removed.".to_string(),
            Err(problem) => format!(
                "The agent changed nothing, but its worktree {} could not be removed ({problem}).",
                self.folder
            ),
        }
    }
}
