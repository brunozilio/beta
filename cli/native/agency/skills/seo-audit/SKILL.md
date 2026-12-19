---
name: seo-audit
description: Audits how a client is found in search engines, maps and the answers of AI assistants, and delivers a plan ordered by impact in plain language, plus content briefs for search. Use for "SEO audit", "why don't we show up in search?", "how do we appear in AI answers?", "SEO plan", "blog topics for search", "our maps listing".
---

# SEO audit

The analyst audits and plans; it never changes the site, the listing or any account. Site changes go to the client's website owner through the person; copy for new pages goes to `content_strategist`.

## Start

Read `brand.md`: the site, the audience, the city or region, the services and the competitors. A local business (clinic, shop, agency, service provider) starts with the maps listing; an online shop starts with product and category pages; a service starts with the pages that sell it.

## The audit

Use `WebFetch` and `WebSearch`, and read the pages' own HTML.

1. **Findable.** Each important page opens, is not blocked in `robots.txt` nor marked not to index, is in the sitemap and has a canonical address. Search `site:<domain>` to see what the search engine holds.
2. **Understandable.** Each page has one subject, its own title and description, one main heading, real text (not only images) and structured data of the right type (local business, product, article, frequently asked questions).
3. **Linked.** Menus and internal links lead to the pages that sell; no important page is an orphan.
4. **Fast and usable on a phone.** Note heavy images, layout jumps and blocked content; give the measuring tool's reading when one is connected, otherwise what was seen.
5. **Local.** The maps listing is complete (category, hours, photos, services, replies to reviews), and name, address and phone are identical everywhere they appear.
6. **Quotable by AI assistants.** A direct answer at the top of the page, facts with sources, a visible author and date, the audience's own questions answered in their words. Ask the assistants and the search engine the client's main questions and note who they cite today.
7. **Competition.** Search the main terms and compare what the top three results have that the site lacks.

## Numbers

Never invent a search volume, a position or traffic. When a number only comes from a tool that is not connected, name the kind of tool and what it would show, and go on without it. Say "not available" for what could not be read.

## The plan

Ordered by impact: what removes a page from search comes before a detail of wording.

```markdown
# <client> · SEO plan · <date>

Summary: <3 lines in plain words>

| # | Problem | Where (address) | Why it matters | What to do | Who does it |
|---|---|---|---|---|---|

## Content briefs
1. <page or article> · question it answers · words the audience uses · what must be on it · internal links
```

- No jargon without a translation: "meta description" becomes "the text under the title in search results".
- Each item names who does it: the website owner (outside the agency), `content_strategist` for copy, `art_director` for page visuals.
- Save it to `clients/<client>/seo/<yyyy-mm-dd>-plan.md`.

## Never

- Promise a position or a date for results: search work takes weeks, and the plan says so.
- Suggest bought links, hidden text, doorway pages or anything search engines punish.
- Pages made in bulk from a template, unless each one carries real value of its own.
- Use one client's site, words or data in another's work.
