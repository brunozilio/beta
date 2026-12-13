---
name: content-calendar
description: Builds a client's monthly content plan and weekly calendar: pillars, cadence, formats, ideas with sources and hooks, production dates with slack for changes, and the read of last month's numbers that decides what to repeat. Use for "ideas for the week", "the plan for next month", "what goes out tomorrow?", "build the calendar", "what worked last month?".
---

# Content calendar

The plan says what the client talks about this month and why; the calendar says which piece goes out when, and who makes it. `content_strategist` owns `strategy.md` (the plan); `social_media` owns `calendar.md`.

## Before planning

1. Read `brand.md` (audience, pillars, voice, channels, cadence, times, forbidden subjects) and `learnings.md`.
2. Read the real queue: what is scheduled, in production and approved (the cards and the scheduler connector). Never plan over what already exists.
3. Read the numbers (below). Repeat a format that worked, never the same subject.

## Reading last month

Pull the account's numbers through the analytics or scheduler connector for the last 30 posts at least. When none is connected, say so in one line and plan from the queue and research alone.

- Weigh shares and saves per reach, retention, non-follower reach and leads above raw views.
- An outlier is a piece above 3 times the account's median for its format. List them with what they had in common (hook type, format, subject, length).
- Read each piece at 7 days and at 30 days. Write the result in `learnings.md`: hypothesis, evidence, confirmed or refuted, next action.
- References from other accounts count only from accounts up to about 10 times the client's size, and only as a pattern, never copied.
- A metric that could not be read is "not available", never estimated.

## The monthly plan (strategy.md)

```markdown
# <client> · <month>

Summary: <5 lines: goal of the month, what changes from last month and why>
Pillars: <pillar · share of posts · why>
Hypotheses to test: <2 or 3, each with how it will be read at 7 and 30 days>
Dates that matter: <launches, seasonal dates, client events, with sources>

## Ideas
1. <working title> · <format> · <channel> · <pillar>
   Hooks: 1. ... 2. ... 3. ...
   Why now: <fact, date, link>
   Structure: <slides or beats in one line>
   Call to action: <one> · Tests: <hypothesis> · Compliance: <note or none>
```

At most 8 ideas in detail; the rest one line each. Present it with `ExitPlanMode` through the main conversation; nothing is produced before stage 1 approval (`content-flow`).

## Format mix

The client's `brand.md` rules; without it, these defaults:

- Short vertical video is the main reach format: a plan never becomes carousels only.
- Carousel: 5 to 9 slides unless the brand says otherwise.
- Stories: 3 to 4 frames 9:16 on each publishing day, with one interaction (poll, question, box) when it fits.
- Professional networks: posts and document carousels, with a behind-the-scenes or opinion tone.
- Text-first networks: short posts and threads.

## The weekly calendar (calendar.md)

```markdown
# <client> · week of <yyyy-mm-dd>

| Publish | Format | Channel | Pillar | Idea | Produce from | Owner | Stage | Card |
|---|---|---|---|---|---|---|---|---|
| Mon 18:00 | short video 9:16 | <channel> | <pillar> | <one line> | Wed prior | video_editor | 2 Copy | cards/<file> |
```

- Spread the pillars over the week; never two similar pieces in a row.
- Keep at least one working day between delivery for approval and publication, so one round of changes fits.
- Each row links its card; the card holds the detail.

## Following up

- Daily: what goes out today and tomorrow, what is late and with whom, what waits on the client for more than a day.
- An empty queue in the next 48 hours is an alert: say it first and propose what can fill it.
- Weekly: what worked and what did not, in numbers, and the proposal for next week.

## Research rules

- Sources from the last 24 to 72 hours for news, 30 days for trends (`trend-research` or `researcher`).
- Only real, checkable sources with link and date. A number not written in the source is never cited. A blocked page counts as title and date only, and is said to be so; a site's own news feed often carries the full text.
- When the person brings their own idea, do not debate it: research it and return the copy and hook options.
