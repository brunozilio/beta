# Draft Container and Screenshots Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Stage 1 of real prototypes: a container of plan mode that writes only the prototype folder, and screenshots of what it serves, on the server and on a worker.

**Architecture:** The sandbox's `frozen` flag becomes a `Posture` (open, frozen, draft) shared by the server and the worker. A capture is one Chromium run in a container of the station's image that joins the draft's network and answers a PNG on its output. A worker says what it knows; the hub refuses what it does not.

**Spec:** `docs/superpowers/specs/2026-12-25-real-prototypes-design.md`, sections 1, 4 and 7.

## Global Constraints

- The task is mounted read-only but `<task>/.agents/prototype`; none of the settings' `mounts` and `environment`; the settings' own network.
- A link in the place of the prototype folder is refused.
- On a worker, at most 20 MB come back, without what the copy's `.gitignore` names.
- Less than 700 MB free on the server refuses a capture.
- Files up to 300 lines, no comments, no external crates, nothing a person sees.

## Review Focus

- `.agents` itself is a link: refused, nothing made behind it.
- A worker of an older version gets a draft request: the hub refuses it, and what crosses is also marked frozen, so it could never run it writable.
- The sync before a draft on a worker: it keeps the mounts of the settings, so it neither deletes them there nor replaces the working container.
- Nothing answers on the port: said so, never a picture of the browser's error page.
- A page of one flat color, dark or light, at any size: refused as blank.

## Tasks

### 1. Posture (`local`, `toolbox`)
- `toolbox/src/tasks.rs`: `draft() -> String`, `prototype(root: &Path) -> PathBuf`.
- `local/src/sandbox/posture.rs` (from `frozen.rs`): `enum Posture { Open, Frozen, Draft }`; `Postures::of(Sandbox)`, `Postures::marked(env) -> Option<Posture>`, `Postures::at(Posture) -> &Sandbox`; `Sandbox::frozen()`, `Sandbox::draft()`.
- `local/src/shell.rs`: `Shell::draft() -> Option<Sandbox>`, the same container its commands use.
- Tests: `a_draft_writes_only_the_prototype_and_brings_nothing_of_the_settings`, `a_prototype_folder_that_is_a_link_is_refused`, `a_command_marked_draft_runs_in_a_third_container_and_frozen_wins`.

### 2. Capture (`local/src/capture.rs`)
- `Shot { port: u16, path: String, width: u32, height: u32 }`, `Shot::checked()`, `command((runtime, container), user, &Shot)`, `ready(runtime, cancelled)`, `Sandbox::captured(&Shot, cancelled) -> Result<Vec<u8>, String>`.
- Tests: `a_shot_names_only_a_page_of_the_container`, `the_browser_joins_the_draft_and_holds_nothing`, `an_answer_is_a_picture_of_the_size_asked_or_the_reason`, `a_server_short_of_memory_takes_no_picture`.

### 3. Worker
- `spec.rs`: `posture: Posture`, `shot: Option<Shot>`; the wire says `frozen` and `draft` for a draft.
- `program.rs` tells `knows: ["draft"]`; `Hub::open -> Result<Handle, Closed>` with `Closed::{Gone, Old(String)}`; frame `REFUSED`.
- `program/mounting.rs`: volumes, with the prototype folder as a part of the task's volume.
- `running.rs` runs a shot with `capture::command`; `errand.rs` sends one without laying files.
- `scripts.rs`, `laying.rs`: the prototype is listed by git's ignore rules; `LARGEST` of 20 MB.
- Tests: `a_draft_crosses_whole_and_an_older_worker_reads_it_as_frozen`, `a_draft_never_reaches_a_worker_that_does_not_know_it`, `only_the_prototype_is_written_in_a_draft`, `a_prototype_leaves_out_what_its_own_gitignore_names`, `a_prototype_that_grew_too_much_does_not_come_back`.

### 4. End to end and `cli/CLAUDE.md`
- `local/src/capture/tests.rs`: `a_page_served_in_the_draft_is_captured`, run only with `<NAME>_DOCKER_IMAGE` naming an image with python3, since it builds the browser's image.
- The worker's own container path runs under the same variable in `worker/src/program/houses/tests.rs`: `a_draft_on_a_worker_serves_a_page_and_is_captured`.
