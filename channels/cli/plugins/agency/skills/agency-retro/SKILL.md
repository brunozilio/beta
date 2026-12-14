---
name: agency-retro
description: Turns every review, correction or "from now on do it this way" into at most one proposed rule per point, written as the exact edit to the client's brand.md or learnings.md, or to a skill or agent as a team override in the workspace's .agents/, shown for approval and written only after the person accepts. Also turns a miss that happened twice into a check. Use after any approval or adjustment notes, any correction from the person, or when someone asks to change how the agency works.
---

# Learning from every review

Every review is training. Run this after each decision on a version (approved or with notes) and after each correction from the person, before the next version or the delivery. A rule exists only after the person accepts it: never say something "is now a rule" before that.

## 1. Read the review

For each note: the piece, the version, the timecode or page, the kind (copy, layout, photo, cut and rhythm, lettering, camera, sound, colour, approval flow), the words of who wrote it. Also what changed in this version and the original request. Read the client's `learnings.md` and `brand.md`: was this already written? Then the written rule was weak: rewrite it more concrete.

An approval without notes teaches too: note what worked (the music, the rhythm, the look, the length, the layout) as a reference.

## 2. Sort each note

| Kind | Where it goes |
|---|---|
| only this piece ("remove the filler at 0:02") | fixed in the next version; nothing recorded |
| a preference or rule of this client | `clients/<client>/brand.md` when it is how the brand looks or speaks; `clients/<client>/learnings.md` when it is what the client approved or refused and why |
| a method that holds for every client | a team override of the skill or agent (section 4) |
| a check that would have caught it | the QA list of the skill used, as a line with how to check |

A client's rule never goes to another client, and never into a skill that every client reads.

## 3. Write the rule

One line, present tense, concrete, with a number when there is one, and how to check it:

```
- <rule>; check: <how>
```

Weak: "better glow". Strong: "glow at most 0.25 on the big word; check: in that frame, no white patch on the face". Merge with an existing similar line instead of adding a second one. Never record a lesson the person did not say or show, and never a password, token or private data.

## 4. Changing a skill or an agent

The skills and agents of the agency come from the plugin and are replaced, for this workspace, by a file of the same name in the workspace's `.agents/`:

- a skill: `.agents/skills/<name>/SKILL.md`;
- an agent: `.agents/agents/<name>.md`.

To change one, copy the current text in full (the same frontmatter and body), apply the one edit, and propose that file. From then on the workspace's file wins, so later plugin updates to that skill do not reach it: say so in the proposal, and keep the override to what the team really needs.

When the workspace is a git checkout, those files are changed only in a worktree and through a pull request, never in place.

## 5. Propose and wait

Show each proposal with `ExitPlanMode` (as subagent: in the APPROVAL block), one rule per proposal: the file, the line before (or "new"), the line after, and the piece it came from. Only after the person accepts, write it with `Edit` or `Write` and show the applied change. Without acceptance, nothing is written and the note holds only for the current piece.

## 6. Two misses make a check

Look at `learnings.md` and the agency's memory for the same miss on an earlier piece. A miss that happened twice is not fixed by one more rule line: propose a check that fails before review (a QA line with a measurable test, a field in the delivery checklist, a question in the brief template), in the skill of the step where it should have been caught.

## 7. Confirm

Reread the written lines: concrete, checkable, no duplicates. In the next delivery, say in one line which learning was recorded and where.

## 8. Weekly

Once a week (a clock watch the person may set with `/watch`): read the week's reviews across clients, count the misses by kind, and propose at most three changes, the strongest first, a check before a rule and a rule before a longer text.
