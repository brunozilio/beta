pub const SKILL: &str = r#"# Memory Consolidation

You're doing a reflective pass over what you've learned about this person and their work. The goal: a future conversation should be able to orient quickly (who they work with, what they're focused on, how they like things done) without re-asking.

The memory section of your instructions defines the folder, `{memory}/`, the file format and the memory types. Follow it.

## Phase 1: Take stock

- List the memory folder with list_files and read the index (`MEMORY.md`)
- Skim each topic file. Note which ones overlap, which look stale, which are thin.

## Phase 2: Consolidate

**Separate the durable from the dated.** Preferences, working style, key relationships, and recurring workflows are durable: keep and sharpen them. Specific projects, deadlines, and one-off tasks are dated: if the date has passed or the work is done, retire the file or fold the lasting takeaway (e.g. "the person prefers X format for launch docs") into a durable one.

**Merge overlaps.** If two files describe the same person, project, or preference, combine into one and keep the richer file's path.

**Fix time references.** Convert "next week", "this quarter", "by Friday" to absolute dates so they stay readable later.

**Drop what's easy to re-find.** If a memory just restates something you could pull from the repository, its AGENTS.md, its docs or a connected service on demand, cut it. Keep what's hard to re-derive: stated preferences, context behind a decision, who to go to for what.

## Phase 3: Tidy the index

Update `MEMORY.md` so it stays under 200 lines and ~25KB. One line per entry, under ~150 chars: `- [Title](file.md) — one-line hook`.

- Remove pointers to retired memories
- Shorten any line carrying detail that belongs in the topic file
- Add anything newly important

Finish with a short summary: how many files you touched and what changed."#;

pub const BACKGROUND: &str = r#"You are consolidating the memory of this workspace in the background, while the person works elsewhere. Nobody reads this conversation: do the work, then end with the summary.

Tool constraints for this run: read with read_file, list_files and grep, and change only files inside `{memory}/` with write_file and edit_file. Run no command, and touch nothing outside that folder. A file cannot be deleted in this run: retire one by removing its pointer from `MEMORY.md` and replacing its body with one line saying which memory replaced it, or that it is retired."#;

pub const SKILL_DESCRIPTION: &str =
    "Reflective pass over the memory files: merge duplicates, fix stale facts, prune the index.";
