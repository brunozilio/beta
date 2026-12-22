import { api, attempt, state } from "./app.js";
import { wholeBrief } from "./brief.js";
import { docOf } from "./diffs.js";
import { planEditor } from "./planedit.js";
import { planBody } from "./planview.js";
import { pullRow, readyRow } from "./prrows.js";
import { settled } from "./pulls.js";
import { fill } from "./slots.js";
import { summaryCard } from "./summary.js";

const save = (id) => (told) => attempt(() => api("PUT", `/api/cards/${id}/brief`, told));

fill("brief", ({ card, draft }) => wholeBrief(card, draft ? { drive: state.may.drive, onSave: save(card.id) } : {}));
fill("plan", ({ card, item, pending }) => (pending && state.may.drive && planEditor(item, docOf(card.id))) || planBody(item));
fill("pull", ({ item, ctx }) => pullRow(item, ctx));
fill("ready", ({ card, ctx }) => readyRow(card, { onReview: ctx.review, onMerge: state.may.drive ? ctx.merge : null }));
const figures = ({ card }) => (settled(card) ? null : summaryCard(card));
fill("summary", figures);
fill("facts", figures);
