---
name: trend-research
description: Finds what people are saying about a subject right now (the last 30 days by default) where they talk for real (forums, video sites, short-video networks, text networks, news) and returns 3 to 5 findings with links, dates and how strong each is. Use for "what are people saying about X?", "what is trending in the niche?", "how did this launch land?", and before a strategy that depends on the moment.
---

# Trend research

The researcher brings the pattern and the source, never someone else's content dressed as the brand's. For paid media hypotheses the same researcher follows `ad-testing`.

## Method

1. **Window.** The last 30 days unless the brief says otherwise. Note the date of every item; anything older is out.
2. **Search source by source** with `WebSearch` and `WebFetch`, using the subject's terms and the variants the audience uses: news, discussion forums, link aggregators, video sites, short-video networks, text networks. Many public forum pages open as JSON when the address ends in `.json`; many sites publish a full-text feed.
3. **Read the comments**, not only the titles: that is where repetition shows.
4. **Group by theme**: what appears in more than one source, what is new inside the window, what divides opinion.
5. **Say what could not be seen**: a source that blocked or asked for a login is out, with one line saying so. Never log into anyone's account and never ask for a social network password. A paid search key, when it exists, lives in a connector or a variable, never in a message or file.

## Strength of evidence

Every finding carries one of these:

| Strength | Means |
|---|---|
| `our-data` | the client's own numbers, read this round |
| `test-with-number` | a test someone ran and published with its numbers |
| `report` | a person's account of what happened, without numbers |
| `guess` | an opinion, a prediction, or praise from whoever sells the thing praised |

A finding without a source link is not kept. Counts (votes, comments, views) only when seen on the page, next to the link.

## Delivery

Save to `clients/<client>/research/<yyyy-mm-dd>-<subject>.md`:

```markdown
# <subject> · <window>

## Findings
1. <one sentence> · <strength> · <link> (<date>)
   Why it matters for <client>: <one sentence>

## What divides opinion
<one or two lines, with links>

## Not seen
<sources that blocked or need access>

## Content ideas
<for content_strategist or social_media: angle and format, one line each>
```

3 to 5 findings, the summary first. Opinion and number stay apart.

## Never

- Research private people: only subjects, brands, products and public profiles.
- Copy text, video or an idea as if it were the brand's.
- Post, comment or send a message anywhere.
