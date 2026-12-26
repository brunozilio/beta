import { api, attempt, mayOn } from "./app.js";
import { wholeBrief } from "./brief.js";
import { docOf } from "./diffs.js";
import { planEditor } from "./planedit.js";
import { planBody } from "./planview.js";
import { reviewComment, reviewOf } from "./findings.js";
import { pullRow, readyRow } from "./prrows.js";
import { settled } from "./pulls.js";
import { fill } from "./slots.js";
import { face } from "./thread.js";
import { summaryCard } from "./summary.js";

const save = (id) => (told) => attempt(() => api("PUT", `/api/cards/${id}/brief`, told));

fill("brief", ({ card, draft }) => wholeBrief(card, draft ? { drive: mayOn(card).drive, onSave: save(card.id) } : {}));
fill("plan", ({ card, item, pending }) => (pending && mayOn(card).drive && planEditor(item, docOf(card.id))) || planBody(item));
fill("pull", ({ item, ctx }) => pullRow(item, ctx));
const commented = (item, card, ctx) => reviewComment(item, { face, ...ctx.finding.of(item, card) });
fill("review", ({ item, card, ctx }) => ctx.finding && commented(item, card, ctx));
fill("reviewed", ({ card, ctx }) => {
  const item = ctx.finding && reviewOf(card);
  if (!item) return null;
  const node = commented(item, card, ctx);
  node.dataset.item = `${item.id}:0`;
  return node;
});
fill("ready", ({ card, ctx }) => readyRow(card, mayOn(card).drive ? { review: ctx.review, merge: ctx.merge, close: ctx.close } : {}));
const figures = ({ card }) => (settled(card) ? null : summaryCard(card));
fill("summary", figures);
fill("facts", figures);
