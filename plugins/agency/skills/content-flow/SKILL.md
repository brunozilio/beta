---
name: content-flow
description: The four stages every content piece goes through (idea, copy, production, final approval), one at a time, each approved before the next, and the card file that tracks a piece through them. Use for any organic content piece from request to ready-to-publish: "send for approval", "make the art", "ask for the video", "what stage is this in?", "the client asked for changes".
---

# Content flow

Every organic piece (post, carousel, short video, story, article) passes four stages. Only one is active at a time, and a stage starts only after the one before it is approved explicitly. Nobody works ahead "to save time".

## The stages

| Stage | What it holds | Who works | Approved by |
|---|---|---|---|
| 1 Idea | concept, goal, format, channel, the angle and why now, in a few lines | `content_strategist` or `social_media` | the approver in `brand.md` |
| 2 Copy | the full text: per slide for a carousel, the script for a video, the caption, the translation under it when the approver reads another language | `content_strategist` or `social_media`, then `copy_editor` | the approver |
| 3 Production | the art or the video, made from the approved idea and copy without changing the text | `art_director` or `video_editor` | the approver, on a review copy |
| 4 Final approval | the final file, caption, cover and date together | `social_media` | the client's approver; then it is ready to publish |

- A change requested goes back to the stage it belongs to, keeping every earlier version.
- Approved copy that changes, for any reason, is approved again before the art or the video is touched.
- Uploading for review never waits: a video without its cover goes up with a frame as a temporary cover, a missing caption goes empty, a missing date goes without one. Say in one sentence what is pending and complete it on the same item.
- Publishing, sending outside and paid generation still wait for the person (see `agency`).

## The card

One file per piece: `clients/<client>/cards/<yyyy-mm-dd>-<slug>.md`, the date being the planned publication day.

```markdown
# <working title>

- Client: <client>
- Stage: 1 Idea | 2 Copy | 3 Production | 4 Final approval | Ready | Scheduled | Published | Archived
- Owner: <agent now holding it>
- Next action: <one line, with its due date>
- Format: <short video 9:16 | carousel N slides | post | story N frames | article>
- Channel: <channel> · Publication: <date time and time zone, or not set>
- Pillar: <content pillar from strategy.md>

## Idea
Goal: <reach, saves, leads, authority, sale>
Angle: <the thesis, and why now, with source and date>
Hooks: 1. <rational> 2. <emotional> 3. <curiosity>

## Copy
<the text per slide or per beat, then the caption; translation under each field when needed>

## Production
Brief sent: <date> to <agent> · Job folder: <absolute path>
Review copy: <path or link, per version>
Final file: <path or link of the exact approved version>
Cover: <path>

## Approvals
| Stage | Version | Who | Date and time | Decision | Note |
|---|---|---|---|---|---|

## Publication
Scheduled: <scheduler link> · Published: <public link and time>
```

Every approval written in the card is also a line in `agency/approvals.md`.

## Talking about a piece

Every message about a piece says in one line: its stage, who holds it, and the next action. "Carousel launch-week · stage 3 Production · art_director · review copy due Thursday 10:00".

## Briefs for production

- To `art_director`: client, kind of piece, the approved text literally per slide, sizes, the photos with absolute paths, the approver. The art director never writes or edits copy.
- To `video_editor`: client, the raw material with absolute paths, the approved script, duration, aspect ratio (9:16 for short vertical video and stories, 4:5 or 1:1 for feed, 16:9 for horizontal), the due time.
- Record who produced each version: a change request goes back to that agent.

## Client changes

Collect everything the client marked into one list, send it to whoever made the piece, follow until the new version exists, and put it on the same card as a new version with one line saying what changed. Approving version 2 never approves version 3.

## Checklist before stage 4

- [ ] The text on the piece matches the approved copy, letter by letter.
- [ ] Mandatory lines present; no banned word from `brand.md`.
- [ ] Format, size, duration and count as briefed.
- [ ] A video has its cover; a carousel has every slide in order.
- [ ] The review copy is light and good quality; the final file is the full-quality one of the same version.
