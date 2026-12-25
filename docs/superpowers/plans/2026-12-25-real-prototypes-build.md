# Build From The Prototype Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Stage 3 of real prototypes: Build begins from the code of the prototype the person picked from, and nothing of the prototype itself reaches a review.

**Architecture:** The board applies the kept patch once, when the work of a Build begins, and records it on the card as `graft` (`patch`, `switch`, `refused`, `told`, `left`). The prompt, the check before the review and the review map read the card and the drawing.

**Spec:** `docs/superpowers/specs/2026-12-25-real-prototypes-design.md`, section 6.

## Global Constraints

- All or nothing, uncommitted, through `Apart`; `git apply` itself refuses a path outside the worktree, in `.git` or beyond a link.
- Sent back twice at most, then the task stops with what is left.
- No new mark or explanation on the page: the picked picture is one more side of a capture.

## Review Focus

- A patch that was applied is not applied again by a retry, a restart or a message; a newer prototype is.
- The turn that carries the picks was never sent: the next message carries them.
- A code rewind to before the build: the next approval applies the patch again.
- The files a patch adds already exist, or a folder of the worktree is a link: nothing changes there.
- A capture with a before and an after: the picked picture stands between them.

## Tasks

1. `Shown.repository` (`toolbox::prototype`, `cli/src/prototype.rs`): the worktree the patch is for.
2. `board/src/drawing/grafting.rs`: `Flow::{grafts, grafted, uncleaned}`, `ungrafted(card)`, `untold(card)`; called from `begins.rs`, `flow.rs`, `concluding.rs`, `undo.rs`. Tests: `the_build_begins_with_the_code_of_the_prototype`, `a_patch_that_does_not_fit_changes_nothing_and_is_given_to_read`, `a_patch_never_goes_through_a_link`, `what_is_left_of_the_prototype_goes_back_twice_and_then_stops`, `only_added_lines_and_names_are_what_is_left`.
3. `drawing::picture(card)`: the picture of the picked mix; `prompts::{prototyped, unclean}`. Test: `the_picture_is_the_one_of_the_picked_mix`.
4. `mapping/picked.rs`: `beside(card, clusters)`; `page/reviewshots.js`: the side `picked`. Tests: `the_picked_picture_stands_beside_the_first_capture_or_alone`, one of the page.
5. End to end, gated by `<NAME>_DOCKER_IMAGE`: a Vite and React project here, and the tool on a worker through the built program.
