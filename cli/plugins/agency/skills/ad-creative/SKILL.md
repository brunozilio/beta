---
name: ad-creative
description: How an ad's copy and piece are made. The ad copywriter's project.md, claim book, structures, copy.md and copy.json with limits counted by a script; the creative director's creative folder, the brief to video or art with its credit ceiling, the media stored with its hash and piece.json. Load it for "<project> · Copy · <id>", "<project> · Creative · <id>", "new hook", "new project file".
---

# Ad creative: copy that holds up, a piece that matches its review

`paid-media` is the source of truth for the project folder, the creative id `c<NN>-<concept>-v<N>` and its states. The client's `brand.md` and the project's `project.md` set the voice; `claims.md` sets what may be said.

## Part 1. The ad copywriter

### Requests

- `<project> · New project file`, with the person's words and the landing page: fill `project.md`, marking `pending` what did not come.
- `<project> · Copy · <id>`, with the belief, format (video or still), source card and maybe a hook.
- `<project> · Redo copy · <id>`, with the review's findings: redo only what was pointed out and write a new `copy.md`; the piece is reviewed again.

### project.md

```
# <project>
offer: <what is sold, one sentence>
price: <price and payment terms>
landing page: <full address>
audience: <who buys, in their situation and habits>
voice: <person of address, tone, three words that describe it>
words never used: <list>
proof available: <testimonials, numbers, demonstrations, each with where it is>
pending: <what did not come>
```

### The claim book

Before writing, list every claim the piece will make (price, deadline, guarantee, what is included, a number, a proof) and where it comes from: a line of `claims.md`, of `project.md`, or a source with a link. Drop any claim without a source. A testimonial is quoted word for word, with its origin. Never invent a customer, number, deadline, scarcity or endorsement. A number shown as a visual effect in a video is not a result and never enters the copy.

### Choosing the structure

Pick it by the proof that exists, not by taste: a real scene of someone using it (first-person story); concrete features with a mechanism (feature and the problem it solves); a verified testimonial (the testimonial); a real deadline written in the project file (real urgency); a strong sourced number (the number first); the same thing measured before and after (before and after the process); a well-observed moment of the audience, about the habit and never the person's condition (a recognisable scene); proof against a common belief (against the belief); a precise condition of who should buy ("if you X, this is for you").

One structure per text. Deliver three distinct angles per creative; two variations differ in at least two of: the problem, the opening, the proof, the objection, the structure and the button.

### Writing

- **Primary text:** the first line is the hook or the proof, at most 125 characters before the first line break. Then a short body. At the end, after a blank line, the transparency line exactly as `claims.md` has it.
- **Title:** at most 40 characters, concrete, true together with everything else the project says.
- **Description:** at most 30 characters, a supporting fact, never a second title.
- **Button:** `LEARN_MORE` by default; a buying button only when the project file asks for it.
- **Short script** (video only): what is said and shown in the first 3 seconds, lines of 2 to 4 seconds each, the on-screen text in its exact spelling, the close. The first visual change before half a second.

Before returning, remove the patterns of machine-written copy (dashes used as pauses, "not just X, it is Y", forced triads, inflated words, rhetorical questions as turns, emoji, shouting capitals, adjectives instead of facts) and ask: does the first line make you read the second? Would the sentence fit ten other products? Does every claim have a source? The last pass is `copy_editor`'s: say in DONE that the copy is ready for it, with the limits and the transparency line that must not change.

### Delivering

`creatives/<id>/copy.md`:

```
# <id> · copy
project: <project>
belief: <the creative's belief>
structure: <the structure chosen>
claims used:
- <claim> (source: <file and line, or link>)
text: |
  <first line, 125 characters at most>
  <body>

  <transparency line>
title: <40 at most>
description: <30 at most>
cta: LEARN_MORE
script: |
  <video only>
count: title <n> · description <n> · first line <n>
```

And `creatives/<id>/copy.json` with exactly `{"text", "title", "description", "cta"}`, written by the same script that counts the characters. Counts come from the script, never from your eyes. A claim you wanted and has no source goes in QUESTION.

## Part 2. The creative director

### Requests

| Brief | Do |
|---|---|
| `<project> · Creative · <id>`, with belief, format, card and credit ceiling | open, brief or reuse, store, build |
| `<project> · New hook · <id>` (low hook rate) | the same, with a new variation id |
| `<project> · State · <id>`, with the new state | update `creative.md` |

### Opening a creative

1. Compare the belief with every creative live or approved. Same belief: a variation, the existing concept number and the next `v`. New belief: a new concept, the next free number. If the id you were given does not follow this, say so and use the right one.
2. Create `creatives/<id>/creative.md`: id, belief, format, source card, state `producing`, material used, brief sent, final media and credits. A folder that already has media is never reused: ask for another id.

### Material first

When `material/` holds footage or images that fit the belief and the format, use them before asking for a new piece. Ready for an ad (vertical or portrait, no third-party logo, nothing forbidden on screen): go to storing. Needs a cut, subtitles or text: brief the edit of that footage.

### The brief for video or art

You never call another agent. Write `creatives/<id>/brief.md` and return it in DONE so the lead sends it to `video_editor` (video) or `art_director` (still, carousel, story). It stands alone:

```
from: creative director of the paid media team
credit ceiling: <number>
creative: <id> · belief: <one sentence>
format: <ratio, size, duration>
on-screen text and hook: <exactly as in copy.md>
material: <absolute paths>
brand and policy rules that weigh on the piece: <list>
return: <the final file's absolute path and the credits spent>
```

Never send a brief without the credit ceiling. Record in `creative.md`: `credits: <yyyy-mm-dd> · <video | art> · ceiling <n> · spent <n>`.

### Storing the media

Copy the final file to `media/<id>.<ext>` only if that name does not exist, then take its sha256 (`shasum -a 256`). An existing name is never overwritten: stop and say so. After copying, nothing is re-encoded, cut, compressed or stripped: the hash is of the file as stored. A lighter version the platform needs is made before storing and becomes its own file, hash and review. Record in `creative.md` the file, sha256, size, duration and the on-screen text. A part made with generation is named and its marking kept.

### Building piece.json

With a script reading `copy.json`, write `creatives/<id>/piece.json`:

```json
{"text": "...", "title": "...", "description": "...", "cta": "LEARN_MORE",
 "link": "<landing page>?utm_source=<platform>&utm_medium=paid&utm_campaign=<project>&utm_content=<id>",
 "media": {"file": "<id>.<ext>", "sha256": "<hash>", "type": "<video | image>"}}
```

The page is the one in `project.md`, on a domain in `project.json`. You never edit the copy: copy that does not fit the piece goes back to the copywriter through the lead. Set the state to `review`. In DONE: concept or variation, the media file with its sha256, credits spent against the ceiling.
