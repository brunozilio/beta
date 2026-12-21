import { api, attempt, state } from "./app.js";
import { briefDoc } from "./brief.js";
import { planBody } from "./planview.js";
import { pullRow, readyRow } from "./prrows.js";
import { fill } from "./slots.js";
import { summaryCard } from "./summary.js";

const save = (id) => (told) => attempt(() => api("PUT", `/api/cards/${id}/brief`, told));

fill("brief", ({ card, draft }) => briefDoc(card, draft ? { drive: state.may.drive, onSave: save(card.id) } : {}));
fill("plan", ({ item }) => planBody(item));
fill("pulls", ({ card, ctx }) => [...card.items.filter((item) => item.kind === "pull").map((item) => pullRow(item, ctx)), readyRow(card, { onReview: ctx.review })]);
fill("summary", ({ card }) => summaryCard(card));
