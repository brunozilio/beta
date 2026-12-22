import { api, attempt, state } from "./app.js";
import { wholeBrief } from "./brief.js";
import { docOf } from "./diffs.js";
import { planEditor } from "./planedit.js";
import { planBody } from "./planview.js";
import { pullRow, readyRow } from "./prrows.js";
import { TIERS, chosenFor, saidOf, tierName } from "./modelgrid.js";
import { fill } from "./slots.js";
import { summaryCard } from "./summary.js";

function modelsOf(card) {
  const now = { model: card.model || state.model, effort: card.effort || state.effort, tiers: card.tiers || {}, shared: state.tiers };
  return ["main", ...TIERS].map((tier) => ({ label: tierName(tier), value: saidOf(chosenFor(now, tier)) }));
}

const save = (id) => (told) => attempt(() => api("PUT", `/api/cards/${id}/brief`, told));

fill("brief", ({ card, draft }) => wholeBrief(card, draft ? { drive: state.may.drive, onSave: save(card.id) } : {}));
fill("plan", ({ card, item, pending }) => (pending && state.may.drive && planEditor(item, docOf(card.id))) || planBody(item));
fill("pull", ({ item, ctx }) => pullRow(item, ctx));
fill("ready", ({ card, ctx }) => readyRow(card, { onReview: ctx.review }));
fill("summary", ({ card }) => summaryCard(card));
fill("facts", ({ card }) => summaryCard(card, state.may.drive ? [] : modelsOf(card)));
