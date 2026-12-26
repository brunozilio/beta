# Prototype Tool Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Stage 2 of real prototypes: the agent makes a copy of the project while planning, writes every option in it, and the person picks from pictures of the running front end.

**Architecture:** The tool lives in the `cli` crate, as the station does, since it needs the draft's sandbox. It copies and shows; the board learns of the pictures by an event of the session, keeps them on the task's shelf and turns the running tool item into a drawing. The kind of file is shared by both in `toolbox::prototype`.

**Spec:** `docs/superpowers/specs/2026-12-25-real-prototypes-design.md`, sections 1, 2, 3, 5, 6 (the patch is only kept) and 7.

## Global Constraints

- 3 decisions of 3 options at most, 27 pictures; two equal pictures are refused.
- 3 failures in a row or 10 minutes of work without a picture shown end in `DrawScreen`. Waiting for a turn on the server or for the person does not count.
- One prototype at a time on the server; a worker follows its own limits.
- The patch is 1 MB at most, without the folder of mocks.
- The owner wants no mark, no reason and no waiting row: the page only shows the picture of each mix where it drew a page.
- Files up to 300 lines, no comments, no external crates.

## Review Focus

- The prototype's own process writes in the copy while the program reads the patch: it is opened without following a link and only as a plain file.
- A decision picked before goes first with its place in the address kept, so the address still opens it.
- The question arrives before the board kept the pictures, or the board could not keep one: the question still shows, as plain choices.
- The agent names `drawing` or `picks` in its call: they never reach the item.
- A server that never opens its port, or that ends at once: its last lines are the answer.

## Tasks

### 1. What is shown (`toolbox/src/prototype.rs`)
- `Way { name, at }`, `Choice { name, options, picked }`, `Shown { switch, width, height, decisions, shots, patch }`; `Shown::read(&Value)`, `value()`, `mixes()`, `address(&[usize])`, `shot(&[usize])`; `opened(path, switch, address) -> String`.
- `toolbox::tasks::shown(root) -> PathBuf`: `.agents/shown`, where the session leaves the pictures.
- Tests: `every_mix_has_its_place_and_its_address`, `a_picked_option_goes_first_and_keeps_its_place_in_the_address`, `the_switch_joins_the_address_before_its_fragment`, `more_than_three_decisions_or_a_missing_picture_are_refused`.

### 2. Asking (`src/tools/draw_screen.rs`)
- `pub fn picked(front, tool, &[Decision], (build, redraw)) -> Result<String, String>`, used by both tools.

### 3. Plan mode (`src/modes/plan.rs`)
- Edits under `.agents/prototype/` are allowed. Test: `the_prototype_is_written_while_planning`.

### 4. The tool (`crates/cli/src/prototype.rs`, `prototype/`)
- `offer(sandbox, home, mode) -> Option<Box<dyn Tool>>`; `describing.rs` (the schema), `copying.rs` (`copied(tree, into)`), `patching.rs` (`SCRIPT`, `patch(file)`), `showing.rs` (install, serve, capture), `turns.rs` (one at a time), `tries.rs` (failures and time).
- `local::capture::{room, unanswered, blank}`, `Sandbox::{offline, rest}`.
- Tests: the copy leaves out what git ignores and never follows a link; three failures end in an illustration and a success starts again; outside planning it is refused; a second prototype waits.

### 5. The board
- `Heed::prototyped(id, event)`; `drawing/prototyped.rs` keeps the pictures and the patch; `Kept::{Drawn, Shown}` in `keeping.rs`; the copy goes with the accepted plan.
- Tests: `a_prototype_becomes_a_drawing_with_its_own_pictures`, `a_failed_prototype_is_no_drawing`, `a_prototype_that_is_no_picture_is_left_out`, `the_copy_goes_with_the_accepted_plan`.

### 6. The page
- `drawing.js` reads `Prototype` items that hold a drawing and shows the picture of the mix. Test: `a_prototype_shows_the_picture_of_each_mix`.

### 7. End to end
- `crates/cli/src/prototype/tests.rs`: 2 decisions of 2 options served by a real page give 4 different pictures and a patch that applies, only with `<NAME>_DOCKER_IMAGE`.
