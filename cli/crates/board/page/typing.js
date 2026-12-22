import { keptBriefs, takeBriefs } from "./brief.js";
import { changedPlan } from "./planedit.js";

export function docTyped(doc) {
  const found = {};
  if (doc.comments?.length) found.comments = doc.comments;
  if (doc.commenting?.text) found.commenting = doc.commenting;
  if (doc.planning && changedPlan(doc.planning)) found.planning = doc.planning;
  const talk = doc.talking?.() || doc.talk;
  if (talk) found.talk = talk;
  return Object.keys(found).length ? found : null;
}

export function gathered({ docs, dock }) {
  const kept = Object.entries(docs).map(([id, doc]) => [id, docTyped(doc)]);
  const written = Object.fromEntries(kept.filter(([, doc]) => doc));
  const briefs = keptBriefs();
  const any = dock || briefs.length || Object.keys(written).length;
  return any ? { dock, briefs, docs: written } : null;
}

export function handedBack(typed, { docOf, dock }) {
  if (!typed) return;
  for (const [id, doc] of Object.entries(typed.docs || {})) Object.assign(docOf(id), doc);
  takeBriefs(typed.briefs || []);
  if (typed.dock) dock(typed.dock);
}
