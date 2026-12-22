import { api, state } from "./app.js";

const FRESH = 2500;

export function docOf(id) {
  return state.docs[id] || (state.docs[id] = { expanded: new Set(), diff: null, map: null, print: "", readers: [], diffError: "", diffAt: 0, hot: 0, feedback: "", open: {}, stage: -1, reach: -1, picked: null });
}

export async function loadDiff(id, force = false) {
  const doc = docOf(id);
  if (!force && Date.now() - doc.diffAt < FRESH) return false;
  doc.diffAt = Date.now();
  const found = await api("GET", `/api/cards/${id}/diff`).then(
    (answer) => ({ diff: answer.diff ?? "", map: answer.map ?? null, print: answer.print ?? "", readers: answer.readers ?? [] }),
    (error) => ({ error: error.message || String(error) }),
  );
  if (found.error) doc.diffError = found.error;
  else {
    doc.diff = found.diff;
    doc.map = found.map;
    doc.print = found.print;
    doc.readers = found.readers;
    doc.diffError = "";
  }
  return true;
}

export function linesOf(id) {
  return (path, from, count) => api("GET", `/api/cards/${id}/lines?${new URLSearchParams({ path, from: String(from), count: String(count) })}`);
}
