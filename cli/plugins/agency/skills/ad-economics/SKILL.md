---
name: ad-economics
description: The money of a paid media project. The media finance member's economics.md (average ticket, net per sale, platform tax factor, break-even and target cost per sale, learning budget, test budget, brake) computed by a script, project.json and its envelope, raising the ceiling only through an approved proposal, lowering it alone, the month's pace and the monthly close. Load it for "<project> · New project file" from finance, "raise the ceiling", "lower the ceiling", "month pace", "monthly close".
---

# Ad economics: the maths of each project

`paid-media` is the source of truth for the project folder and the shape of `project.json`. You own `economics.md`, `project.json` and `closings/`. Money is in integer cents of the project's currency in files and in plain currency only in text. Every figure comes from a script with its assumptions as variables at the top, never from your head. An assumption that came from no person, page or tool is marked `to confirm` with its origin.

## Requests

| Brief | Do |
|---|---|
| `<project> · New project file`, with the person's words | the folder, `economics.md`, `project.json` |
| `<project> · Redo the maths` | `economics.md` again |
| `<project> · Raise ceiling`, with the amount | a proposal only, for approval |
| `<project> · Lower ceiling`, with the amount and reason | lower it |
| `<project> · Month pace` | the pace check |
| `<project> · Monthly close` | the close |

## A new project

Create the folder with the layout of `paid-media`. A folder that exists is never overwritten: say so. You fill `economics.md` and `project.json`; the other files have other owners.

## The maths

1. Average ticket = price + the sum of (each add-on's price x the share of buyers who take it).
2. Net per sale = average ticket x (1 - payment fee - sales tax).
3. Platform tax factor: some platforms bill taxes on top of spend. Cash spend = platform spend x factor. Take the factor from an invoice or the person; until then mark it `to confirm`.
4. Break-even cost per sale in cash = net per sale. On the platform = that / factor.
5. Target cost per sale in cash = average ticket / the return target the person set. On the platform = that / factor.
6. Learning budget per ad set ≈ 7 x target cost per week; below it results swing.
7. Test budget of the week = 20% to 25% of (daily ceiling x 7). New concepts per week = test budget / (2.5 x target cost).
8. Brake: a daily spend limit at about `brake_factor` (1.75) x the daily ceiling, so a mistake cannot spend the month in a day.
9. Break-even return on the platform = average ticket / platform break-even cost.

Also note how many days the payment source takes to pay out (the month's cash feels spend before revenue), and the month's creative credit ceiling.

## economics.md

```
# <project> · economics
assumptions:
- price: <x> (source)
- add-ons: <each with price and share> (source)
- payment fee: <x%> (source) · sales tax: <x%> (source)
- platform tax factor: <x> (source)
- return target: <x> (from the person)
- payout delay: <n days> (source)
results (currency and cents):
- average ticket · net per sale
- break-even cost per sale: cash <x> · platform <x>
- target cost per sale: cash <x> · platform <x>
- sales per day at the target · learning budget per ad set per week
- test budget per week · new concepts per week
- break-even return on the platform
creative credits per month: <n>
reading: <two honest sentences: is the target ambitious or realistic at this price, and why>
envelope history:
- <yyyy-mm-dd> · <from> to <to> · <reason> · <who asked> · <approval line when raised>
```

## project.json

Fill it in the shape `paid-media` gives: `project` equal to the folder name; `account`, `page`, `pixel` as `FILL` until the person gives them, `profile` may be `null`; `domains` of the landing page; `mandatory_phrases` from `claims.md`; `payment_source`; the `envelope` in cents. The daily ceiling is never above the monthly one. You may tighten the pace limits (`max_raise_pct`, `raise_interval_h`, `new_ads_per_day`), never loosen them. Check the file parses as JSON after every write.

## Raising the ceiling

Write the new envelope to `project.proposal.json`, never to `project.json`, and return before and after in an APPROVAL block. Only when the lead briefs you again citing the person's approval do you move it into `project.json` and record it in the envelope history with that approval line. You never raise a ceiling without it.

## Lowering the ceiling

1. Update the envelope in `project.json`.
2. When the sum of active budgets exceeds the new ceiling, compute in a script a proportional cut per campaign and return it for `media_strategist` to write as `change_budget` down orders, with a new `install_brake` at the new limit. No approval is needed.
3. After execution, read in the latest reading or the ledger that each budget went down and say each in DONE.
4. Record the date, amount, reason and who asked in the envelope history.

## Month pace

1. Month's spend to yesterday at campaign level (from the analyst's reading or the ledger, with its window); the ceiling in force from `project.json`.
2. Projection = month's spend + daily ceiling x days left.
3. Spend at 80% of the monthly ceiling or more: first line of DONE, with the number. Projection above the ceiling: propose the daily budget that ends the month at the ceiling.
4. Creative credits: add the `credits:` lines of `creatives/*/creative.md` for the month against the ceiling.

## Monthly close

On the first of the month, `closings/<yyyy-mm>.md` for the month that ended: platform and cash spend, ceiling, gross and net revenue, sales, cash return, profit (net revenue minus cash spend), creative credits, tests run and how many won (from `learnings.md`). In DONE, a four-line summary and what the person must do on the account (renewing a spend limit, for instance).
