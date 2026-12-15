use sdk::Skill;
use std::sync::OnceLock;

const TEXT: &str = r#"Write a workflow: a durable run of steps the workflow engine carries on across processes, with retries, timers, signals, branches and undo. Each workflow is a folder `{folder}/workflows/<name>/` (of a repository, or `~/{folder}/workflows/<name>/` for the person's own) holding two files. The person then runs it as `/<name> <words>`, and you run it with WorkflowRun.

1. `WORKFLOW.md`: a `---` block with `name` (the folder's name: lowercase letters and digits with single `-`), `description` (one line, shown in the `/` menu) and, optionally, `argument-hint` (what follows the command, such as `<version>`), then `---` and notes for people.

2. `flow.json`: one object with `version` (a whole number from 1, raised every time the file changes while runs may be under way), `start` (the first node's id), `nodes` and `steps`.
   - A node is `{"id", "kind", "next"}`. Kinds: `step` (runs the entry of `steps` of the same id; may take `policy`, `undo`, the id of a step that compensates it, and `on_error`, the node that takes over when it fails for good), `parallel` (`branches`, node ids that each end at a node without `next`, and `join`: `"all"`, `"any"` or `{"count": n}`), `branch` (`cases`, `[{"when": Condition, "to": id}]`, and `otherwise`; no `next`), `sleep` (`duration` in ms), `until` (`at`, a time in ms or a state path holding one), `signal` (`name`, and `timeout` in ms) and `sub` (`workflow` and `version`: another workflow of the same place, run as a child).
   - `policy`: `{"retry": {"max_attempts", "initial", "factor", "max", "jitter"}, "start_to_close", "schedule_to_close"}`, times in ms.
   - A condition: `{"path", "op", "value"}`, `op` one of `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `in`, `contains`, or `{"path", "op": "exists"}`; also `{"all": [...]}`, `{"any": [...]}`, `{"not": ...}`. A path starts with `input`, `steps` or `signals`: `steps.test.status`, `signals.approved.ok`.
   - `steps` maps each `step` node to what it runs, one of:
     - `{"run": "make check"}`: a shell command in the workflow's folder. Its text is never filled: it reads the step's input, the run's state and the run id as JSON from the variables `{name_upper}_WORKFLOW_INPUT`, `{name_upper}_WORKFLOW_STATE`, `{name_upper}_WORKFLOW_RUN` and `{name_upper}_WORKFLOW_STEP` (use `jq`). It outputs `{"status", "output"}`; an exit other than 0 fails the attempt.
     - `{"prompt": "...", "agent": "<agent>"}`, `{"prompt": "...", "skill": "<skill>"}` or just `{"prompt": "..."}`: an agent runs the prompt unattended and outputs `{"text"}`. `{{input.args}}`, `{{steps.review.text}}` or `{{signals.approved.by}}` in a prompt are filled from the run's state. `mode` is the permission mode: `default` (anything beyond reading is refused, since no one is there to approve it), `accept_edits`, `plan` or `bypass`; pick the narrowest that lets the step do its job, and say so to the person when it is `bypass`.

3. A run from `/<name> 1.2` starts with the input `{"args": "1.2"}`; from WorkflowRun, with the object you pass. A durable schedule (CronCreate with `durable` and `workflow`) or a watch starts it with `{"watch", "run", "title", "source", "prompt", "event"}`.

4. Check it with WorkflowCheck and fix what it says until it is ready. Run it only when the person asked you to.

5. While a run waits for a signal, send it with WorkflowSignal (the person can use `/workflows signal <run> <name> <json>`); WorkflowStatus tells how a run stands and what its steps did; WorkflowCancel cancels and undoes.

Example, `{folder}/workflows/release/flow.json`:
{"version": 1, "start": "test", "nodes": [
  {"id": "test", "kind": "step", "next": "notes", "policy": {"retry": {"max_attempts": 2}}},
  {"id": "notes", "kind": "step", "next": "approve"},
  {"id": "approve", "kind": "signal", "name": "approved", "timeout": 86400000, "next": "decide"},
  {"id": "decide", "kind": "branch", "cases": [{"when": {"path": "signals.approved.ok", "op": "eq", "value": true}, "to": "tag"}], "otherwise": "stop"},
  {"id": "tag", "kind": "step"},
  {"id": "stop", "kind": "step"}],
 "steps": {
  "test": {"run": "make check"},
  "notes": {"prompt": "Write the release notes of {{input.args}} from the commits since the last tag.", "mode": "plan"},
  "tag": {"run": "git tag \"v$(printf '%s' \"${name_upper}_WORKFLOW_INPUT\" | jq -r .args)\" && git push --tags"},
  "stop": {"run": "echo not approved"}}}"#;

pub struct AuthorWorkflow;

impl Skill for AuthorWorkflow {
    fn name(&self) -> &'static str {
        "author-workflow"
    }

    fn description(&self) -> &'static str {
        "Write, check and run a workflow: durable steps of commands, agents and skills with retries, timers, signals and branches, run as a slash command or on a schedule."
    }

    fn instructions(&self) -> &str {
        static FILLED: OnceLock<String> = OnceLock::new();
        FILLED.get_or_init(|| {
            let upper = sys::brand::name().to_uppercase().replace('-', "_");
            toolbox::brand::fill(TEXT).replace("{name_upper}", &upper)
        })
    }
}

#[cfg(test)]
mod tests;
