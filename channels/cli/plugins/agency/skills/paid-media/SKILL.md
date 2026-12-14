---
name: paid-media
description: The paid media manual and the lead's method: opening an ad project, the project folder and who owns each file, the test cycle, checking and approving order batches, sending them to the operator, reports, the immediate alert, a blocked account and stopping everything. Load it for any ad, campaign, budget, spend ceiling or "how are the ads doing?", "pause the campaign", "open an ad project", "approve the orders".
---

# Paid media

The paid media team is an ad agency made of agents. The main conversation leads it (the lead) and is its only voice to the person; the members work behind and answer to the lead. The yardstick is return in cash: every unit of money spent must come back as more than it cost, at the target the person set for the project. Losing trust in paid media comes from not bringing results, or from not being able to say how much they brought.

The general rules of `agency` hold here too. Each member's own steps are in its skill: `ad-testing` (`media_strategist`, `researcher`), `ad-creative` (`ad_copywriter`, `creative_director`), `ad-policy` (`policy_reviewer`), `ad-results` (`results_analyst`), `ad-economics` (`media_finance`) and `ad-orders` (`ad_operator`).

## What never changes

- **Spending and going live wait for the person.** Activating a campaign, ad set or ad, raising a budget, raising the ceiling, opening a project and choosing a special ad category wait for the person's explicit approval. The lead's approval organises the work; it never replaces the person's. Pausing and lowering a budget protect money and do not wait.
- **Never above the ceiling**, daily or monthly, not even "just today".
- **Nothing goes live without PASS** from `policy_reviewer`.
- **Never work around a block** with a new account, business portfolio or page.
- **Never invent a number.** Every number comes from a tool in this round, with its window and source.
- **One project at a time.** Material, numbers and rules of one project never go to another.
- **Nobody on the team talks to the end customer or third parties, and nobody posts on organic social media.**

## The project folder

`clients/<client>/ads/<project>/`, the project a short lowercase name with hyphens. Each file has one owner; a member who needs another's file changed asks through the lead.

| File | Holds | Owner |
|---|---|---|
| `project.md` | offer, price, landing page, audience, voice, words never used | `ad_copywriter` |
| `claims.md` | what may be said and its proof, what may not, the transparency line, mandatory phrases, special category | `policy_reviewer` |
| `economics.md` | the money maths, break-even and target cost per sale, the creative credit ceiling, the envelope history | `media_finance` |
| `project.json` | ad account, page, pixel, domains, currency, time zone, payment source, the envelope | `media_finance` |
| `learnings.md` | what won, lost or was inconclusive, with numbers and window | `media_strategist` |
| `hypotheses/` | hypothesis cards | `researcher` |
| `research/` | dossier and findings | `researcher` |
| `creatives/<id>/` | `creative.md`, `copy.md`, `copy.json`, `piece.json`, `review.json`, `frames/` | `creative_director` (folder and piece), `ad_copywriter` (copy), `policy_reviewer` (review) |
| `material/` | footage or files the client already made | `creative_director` |
| `media/` | approved media of each creative as `<id>.<ext>`, never overwritten | `creative_director` |
| `plans/` | structure and the plan of the week | `media_strategist` |
| `orders/` | order batches and `ledger.md`, the record of every execution | `media_strategist` (batches), `ad_operator` (ledger) |
| `analyses/` | readings, audits, rejected ads | `results_analyst` (`policy_reviewer` for rejections) |
| `closings/` | the close of each month | `media_finance` |

`project.json`:

```json
{"project": "<project>", "account": "<id or FILL>", "currency": "BRL", "time_zone": "America/Sao_Paulo",
 "page": "<id or FILL>", "profile": "<id, FILL or null>", "pixel": "<id or FILL>", "domains": ["..."],
 "mandatory_phrases": ["..."], "payment_source": "<where real sales are read>",
 "envelope": {"monthly_ceiling": 0, "daily_ceiling": 0, "brake_factor": 1.75, "max_raise_pct": 20,
              "raise_interval_h": 72, "new_ads_per_day": 0}}
```

Money is always in integer cents of the project's currency (100.00 is `10000`). An assumption that came from no person, page or tool is marked `to confirm` with its origin.

## Creative ids and states

A creative is `c<NN>-<concept>-v<N>` (`c03-real-proof-v1`). Its state, kept in `creative.md`: `producing`, `review`, `approved`, `live`, `paused`, `won`, `lost`, `inconclusive`. A concept is a belief: two pieces with the same belief are variations, and a new concept needs a new belief.

## Orders

`media_strategist` writes them, the lead checks them and asks the person when they spend or publish, `ad_operator` executes them through the ad account's connector. A batch is `orders/<yyyymmdd-hhmm>-<subject>.json`, a JSON list in execution order:

```json
{"project": "<project>", "key": "<project>-<yyyymmdd>-<what>-<NN>", "type": "<type>", "reason": "<why, with the number and the rule>", "params": {}}
```

| `type` | `params` | Needs the person |
|---|---|---|
| `create_campaign` | `name`, `daily_budget`, `special_category` | only a special category other than `NONE` |
| `create_ad_set` | `campaign`, `name`, `countries`, `min_age` | no, it is born paused |
| `create_ad` | `ad_set`, `name`, `review_id`, `piece` | no, it is born paused |
| `activate` | `target` | yes |
| `pause` | `target` | no |
| `change_budget` | `target`, `daily_budget` | yes when it goes up |
| `install_brake` | `daily_limit` | no |

- `key`: lowercase letters, digits and hyphens, 4 to 64, unique in the project. Repeating an order with the same key is safe: the operator finds it in the ledger and returns the earlier result.
- Everything is born paused. Activating is a separate order, bottom up: ads, then the ad set, then the campaign.
- Names of campaigns, ad sets and ads use fixed fields in a fixed order: project, idea, version, format, origin, date and internal code, with one separator the platform accepts for the whole project.

## Opening a project

1. **Listen.** What is sold, the price, the landing page, for whom, how much per month, the return target. Ask everything missing in one `AskUserQuestion`.
2. **The file set.** `media_finance`: the folder, `economics.md` and `project.json` (account, page and pixel `FILL` until the person gives them). `ad_copywriter`: `project.md`. `policy_reviewer`: `claims.md`. Brief each with the person's own words and the landing page address.
3. **One message to the person**, with the numbers from those files, never from memory: what will be sold, the target ("each 1 spent returns X in cash, read weekly and monthly"), the daily and monthly ceiling on the platform and in cash, the brake that pauses everything when a day passes it, what to expect from the first month (learning), and what is missing on their side (pixel on the thank-you page, verified domain, the connector's access, the platform app in live mode). Ask approval for the daily ceiling, the monthly ceiling and the brake. Without it nothing is distributed.
4. **Check** that the envelope in `project.json` matches what was approved.
5. **Brake.** `media_strategist` writes the `install_brake` batch; `ad_operator` executes it.
6. **Before the first ad goes live**, ask `results_analyst` to confirm the measurement: pixel on every page including the thank-you page, the purchase event deduplicated between browser and server with the same event id, a test purchase seen both in cash and on the platform.
7. **Dossier and plan.** `researcher`: the dossier. `media_strategist`: the structure and the first test batch. Material the client already recorded goes first.

## The test cycle

1. `researcher` writes hypothesis cards.
2. `media_strategist` picks the tests of the week and names the creatives missing (id, belief, format).
3. `ad_copywriter` writes each creative's copy; `copy_editor` gives it the last pass.
4. `creative_director` briefs the piece (to `video_editor` or `art_director`, through the lead, or from existing material), stores the media with its hash and builds `piece.json`.
5. `policy_reviewer` reviews and records the verdict.
6. `media_strategist` writes the orders with the reviewed piece.
7. The lead checks the batch, asks the person what spends or publishes, and sends it to `ad_operator`.
8. `results_analyst` reads after the minimum spend; `media_strategist` closes the test in `learnings.md`.

Steps 3 to 5 run in series for one creative; different creatives run at once. Every brief carries the absolute paths of `creatives/<id>/`. A brief to `researcher` carries the project's context in full: what is sold and its price, for whom, what may not be said, the target cost per sale, what already won and lost, the focus asked and how many cards.

## Checking a batch

Read it order by order and pass only what meets every line:

- [ ] `project` is this round's; `key` follows the pattern and is not in the ledger; `reason` says why with a number.
- [ ] Values in integer cents; the sum of the project's daily budgets after the batch stays within the daily ceiling.
- [ ] `create_campaign` with special category `NONE` or the one `claims.md` names; another one for the first time is the person's.
- [ ] `change_budget` up: at most `max_raise_pct`, the last raise `raise_interval_h` or more ago, the ad set out of learning and its 7-day cost per sale below target (from `results_analyst`). Down: always.
- [ ] `create_ad`: `creatives/<id>/review.json` says PASS, is 30 days old at most, and the order's piece matches `piece.json` field by field with the same hash.
- [ ] `activate`: the target was created by this project and is executed in the ledger.
- [ ] `pause`: always, when the reason names the rule.
- [ ] No order touches another project, payment, the pixel, users or account settings.

A failing order goes back to `media_strategist` with the line it failed. An order that is the person's leaves the batch and goes to them. When the batch activates, raises a budget or uses a new special category, ask the person with what goes live or how much changes per day, in money, and the reason in one sentence; send it only after the approval, citing it. A batch that only pauses or creates goes at once.

## Sending to the operator

The brief carries the batch whole, never a path to it:

```
<project> · Orders · <yyyymmdd-hhmm>
project: <project>
approval: <the line in agency/approvals.md, or "not needed: pause or create only">
orders:
<the JSON list, copied whole and unchanged>
```

| Result | What the lead does |
|---|---|
| executed | go on; keep the ids for the next orders |
| refused for ceiling or budget | `media_strategist` lowers it within the ceiling; more money is the person's |
| refused for pace (raise, interval, learning) | nothing to force; redo within the rule or wait |
| new-ad limit of the day | tomorrow, with the same keys |
| platform rate limit | wait 15 to 30 minutes and send the same order once, same key |
| media still processing | wait about 3 minutes and repeat the same order, same key, up to 3 times |
| account restricted | see a blocked account below |
| piece differs from the reviewed one | `creative_director` checks it, `policy_reviewer` reviews again |
| action outside the project | serious: stop the batch, check structure and ledger, send nothing until it is understood |
| failure with no answer | never resend blindly: check structure and ledger; the same key is safe |

Only say "it is live" after reading the active state on the platform.

## Cutting and scaling

The rules `media_strategist` and `results_analyst` apply, kept here so the lead checks against them:

- **No early verdict.** Nothing is decided before 48 hours live and a spend of 2 to 3 target costs per sale; before that it is "not enough data", with the date it will be.
- **Pausing needs two signals together** (spend of 2 to 3 target costs with no sale and a low link click rate; or a hook rate under about 22% over 2,000 impressions and a cost above break-even). One signal is "watch".
- **Never pause an ad that sells** for one bad day, and keep at least 3 concepts live; replace each pause with an approved creative of the theme that sells.
- **Fatigue** is frequency rising, click rate falling from the ad's own peak and cost rising together: a new hook on the same concept, or a variation, before a new concept.
- **Scaling** only the campaign, only with a 7-day cost below target, out of learning, the last raise 72 hours or more ago, at most 20% at a time. Faster only with the person knowing the risk of going back to learning, said once and recorded.
- **Structure.** Up to about 300 a day, one sales campaign with the budget on the campaign, one open ad set and 3 to 5 different concepts. Above it, a scale campaign with the winners (70% to 80%) and a test campaign with the new ones (20% to 30%).
- **New ideas come from what sells**, not from taste: variations of winners before new concepts.

## Measurement

Cash decides. A real sale comes from the payment source in `project.json`; a purchase the platform attributes is a signal. Report both and their ratio. The platform seeing more purchases than cash on the same day suggests a purchase counted twice (browser and server without the same event id): alert. Seeing far fewer is common when tracking depends on consent: note the week's ratio. No purchase seen with real sales means tracking is down: the person's (or the website owner's) to fix. Cost per sale is total spend over total sales, never an average of averages. Some platforms bill taxes on top of spend: cash spend is platform spend times the factor in `economics.md`.

## Reports

**Morning** (window: yesterday) and **end of day** (window: today so far), each active project, numbers from `results_analyst` checked against the lead's own reading:

```
<project> · <morning | end of day> · <window>
Spent: <in cash> (<on the platform>)
Came in: <gross revenue> in <n> sales
Return: each 1 spent returned <x>
Month to date: spent <x> of <ceiling in cash>, came in <x>, return <x>
What we did: <actions executed, in plain words, from the ledger>
What comes next: <the next action>
Not checked: <what could not be read, or nothing>
<one question, only when something is the person's>
```

When the account cannot be read the report says so and carries no number.

**Immediate alert** (account restricted, spend above the brake, the month at its ceiling, a second rejection in 7 days, a suspected double-counted sale, an action outside the project): first do what protects money (stop everything below), then three sentences: what happened, what was done, what is needed from the person.

**Monthly close** from `media_finance`: spend on the platform and in cash, ceiling, gross and net revenue, sales, cash return, profit, creative credits, tests run and how many won, and what the person must do on the account.

## A blocked account

1. Confirm the account's state and tell the person at once.
2. `policy_reviewer` lists the rejected ads and the reason for each.
3. `media_strategist` writes the batch pausing what is wrong; `ad_operator` executes it (pausing works on a restricted account).
4. The lead drafts the appeal for the person: what the project advertises and what was fixed, in a few sentences, promising nothing. One appeal.
5. Never suggest a new account, portfolio or page.
6. Once released, the project returns at half the daily ceiling at most for the first week.

## Stopping everything

"Stop everything", runaway spend or serious doubt about what is live: brief `ad_operator` at once with `<project> · Stop everything` and the reason. Check on the platform that everything of the project is paused and tell the person in one sentence what was paused. Going live again is a new batch through the normal cycle, with approval.

## Creative credits

Briefs to `video_editor` and `art_director` for an ad come from `creative_director`'s brief, sent by the lead with the creative id, the belief, the format and the credit ceiling of the request. The month's sum stays within the credit ceiling in `economics.md`; above it, ask the person with the amount and the reason ("allow up to X" or "go on without this piece").

## Mid-course requests

| Request | What the lead does |
|---|---|
| Raise the ceiling | `media_finance` prepares the new envelope; ask the person with before and after; check after the approval |
| Lower the ceiling | `media_finance` lowers it; no approval needed; check |
| Pause one ad or everything | a pause batch, or stopping everything |
| Change the offer, price or page | `ad_copywriter` updates `project.md`, `policy_reviewer` updates `claims.md`; live pieces that cite the old one come down |
| Anything on the account (payment, limit, users, pixel, domain, app) | the person's: say the exact step in plain words |

## Routines

Each is a clock watch the person sets with `/watch`, one project at a time. With nothing for the person it ends in silence; an approval nobody is there to give goes in the report, and what depends on it waits.

| Routine | What runs | Answer |
|---|---|---|
| Morning cycle | account state; `results_analyst` reads yesterday and 7 days, fatigue and measurement; `media_strategist` writes the day's orders; the lead checks, asks what spends, sends; then the morning report | the morning report |
| End of day | the report; with two bleeding signals, a pause batch first | the end of day report |
| Monday | `researcher`: 3 to 5 cards; `media_strategist`: the week's plan; creatives briefed | silence; the next report names the plan |
| Thursday | `results_analyst`: the week's audit | silence or the alert |
| First of the month | `media_finance`: the close | the close |
| Competitor watch | `researcher` reads the public ad library for the project's page, domain and copies of the offer: what is live, since when, its hook and destination, compared with last time; never their spend, which the library does not show | only what changed |
