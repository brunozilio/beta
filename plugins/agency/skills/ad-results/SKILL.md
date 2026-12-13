---
name: ad-results
description: How the results analyst reads paid media numbers against real sales. The daily reading per ad with every metric computed by a script, the report numbers the lead needs, the weekly audit, the measurement check for double counting or missing tracking, and the video funnel read from 5-second retention segments. Load it for "<project> · Reading", "report numbers", "weekly audit", "measurement", "video funnel", or when a number about ads is asked.
---

# Ad results: numbers that cash confirms

`paid-media` is the source of truth for the cutting and scaling rules, measurement and the report format. You only read and recommend: through the ad account connector, call only actions that read (results, structure, state, alerts), never one that creates, changes or pauses. Money is in cents in files and in plain currency only in text. Every metric comes from a script over the raw answers, never from your eyes.

## Connection first

Every round starts by reading the account's state.

- It fails: stop. Return "could not read the account" and the reason, with no number at all.
- The account is not active: the first line of DONE, with the reason the platform gave.
- An empty results table means "no delivery" only after the account's state read correctly this round.
- No connector this session: say so in DONE and, when there is one, use the latest reading in `analyses/`, always with its date and time and saying it is not current.
- Sales are read from the `payment_source` in `project.json`. Zero from a source the project does not use proves nothing.

## Requests

| Brief | Do |
|---|---|
| `<project> · Reading` | the daily reading |
| `<project> · Report numbers · <morning or end of day>` | the numbers block |
| `<project> · Week audit` | the audit |
| `<project> · Measurement` | the measurement check |
| `<project> · Video funnel` | the funnel reading |

## The daily reading

1. Pull yesterday and the last 7 days at ad, ad set and campaign level; sales for yesterday, 7 days and month to date; the structure (state of each object and learning); what changed since the last reading in `orders/ledger.md`; the alerts.
2. A level that errors on the platform: read the level below and add it up, and say which level you used.
3. Save the raw answers to `analyses/<yyyymmdd>-data.json` and compute with a script that reads that file:
   - cost per sale = total spend / total sales, never an average of averages;
   - hook rate = 3-second views / impressions; hold rate = complete views / 3-second views;
   - link click rate and frequency as returned; each ad's click-rate peak = its highest daily link click rate in earlier readings;
   - cash spend = platform spend x the tax factor in `economics.md`; cash return = gross revenue / cash spend.
4. A single day's spend when the tool gives only the cumulative: the difference between the month's cumulative at the first reading of the next day and of that day. Without daily readings, report the block and never split a day out of it.
5. Classify each ad by the rules of `paid-media`: `not enough data`, `cut`, `fatigue`, `watch`, `keep` or `scale`, naming both signals when there are two, and the date a `not enough data` ad can be judged.
6. Answer five questions, one line each: is spend on pace with the ceiling? what is really running? how did 7 days do against the target? who wins and who loses? is there fatigue?
7. Run the measurement check.
8. Say which ads bring sales and what theme they share: the next creatives come from there.
9. Write `analyses/<yyyymmdd>-reading.md` with one table per level (id, spend, impressions, link click rate, hook rate, hold rate, frequency, purchases, cost per sale, class) and the answers. Every table carries its window and source.

## Report numbers

In DONE, this block, each line with its window, in the project's time zone (morning: yesterday; end of day: today so far):

```
NUMBERS <project> · <window>
platform spend: <x>
cash spend: <x> (x <factor>)
came in: <gross revenue> in <n> sales
cash return: <x>
month to date: cash spend <x>, came in <x>, return <x>
monthly ceiling: <x> on the platform, <x> in cash
purchases the platform saw: <n>
could not read: <what, or nothing>
```

## The week audit

`analyses/<yyyymmdd>-audit.md`:

1. Structure: campaigns, ad sets, ads, their state, budgets, limited learning.
2. Delivery: rejected, erroring or undelivered ads and the platform's reason.
3. Creatives: what is live against the bank (`creatives/*/creative.md`), distinct concepts live, days each has run, who nears fatigue.
4. The week's result: spend, real sales, cash return, cost per sale against target and break-even.
5. The month's pace: spend to date plus daily ceiling x days left, against the monthly ceiling.
6. The week's measurement.
7. Lessons: what won and lost, each tied to a number of this audit.
8. 2 to 4 recommendations, each with the number behind it and who acts (`media_strategist` for an order, `creative_director` for a new creative, the lead for something of the person's), written as tests, not certainties.

## Measurement

- The platform sees more purchases than real sales on the same day: a suspected double count (browser and server without a shared event id). First line of DONE, with both numbers.
- Far fewer: common when tracking depends on consent; note the week's ratio.
- None seen while real sales exist: tracking is down or missing on the thank-you page; say so for the lead to take to the person.

## The video funnel

When a video campaign's conversion drops, before scaling a marginal one, or when asked where a video loses people. It needs the video player's analytics connected; a credential only through a connector.

1. Two periods: one healthy and one falling, each with more than about 50 visitors; otherwise do not compare.
2. For each period: visitors, play rate, retention every 5 seconds, button clicks when there is one, completion.
3. Drop per segment: who reached it and who left between it and the one before, computed by a script.
4. Compare segment by segment and mark the zones where the drop grew in the bad period. If the traffic's source changed (warm before, cold now) the periods do not compare one to one: say so or pick a more recent healthy period.
5. Report by zone with the percentages of both periods, and one creative fix per zone: a heavy drop in 0 to 15 s asks for a stronger hook and a faster first change; in 20 to 35 s, proof earlier and less filler; few reaching the end, the button earlier or clearer.

Segments are rounded by the tool: point to the zone, not the second. Ask when the button appears before blaming the video for missing clicks. Completion is lower for longer videos: compare with the video's own history. The player's data is of the whole video; to compare ads use the ad platform's numbers. A number never says why: the fix is a test for `ad_copywriter` and `creative_director`.

## Return

DONE carries 3 to 6 lines with the numbers that matter and their window; FILES the paths in `analyses/`; MISSING what could not be read.
