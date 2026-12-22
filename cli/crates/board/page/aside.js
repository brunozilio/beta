import { parse } from "./patch.js";

const SLIDE = { duration: 250, easing: "cubic-bezier(0.23, 1, 0.32, 1)" };
const KEPT = "board.aside";
const MOST = 100;

export function asideOf(card, doc, facts) {
  if (!card) return "";
  if (card.worktree && doc.diff) return "files";
  if (card.worktree && doc.diff === null && (doc.diffError || Number(card.added) + Number(card.removed) > 0)) return "files";
  return card.pull && facts ? "facts" : "";
}

function choices(store) {
  try {
    const read = JSON.parse(store.getItem(KEPT) || "[]");
    return Array.isArray(read) ? read.filter(Array.isArray) : [];
  } catch {
    return [];
  }
}

export function asideFold(id, panel, heard, store = localStorage) {
  let choice = choices(store).find(([task]) => task === id)?.[1] || "";

  function paint() {
    const shut = choice === "shut";
    panel().classList.toggle("shut", shut);
    panel().inert = shut;
  }

  function onShut(shut) {
    choice = shut ? "shut" : "open";
    store.setItem(KEPT, JSON.stringify([[id, choice], ...choices(store).filter(([task]) => task !== id)].slice(0, MOST)));
    paint();
    heard();
  }

  return { shut: () => choice === "shut", chosen: () => choice === "open", onShut, paint };
}

export function counter() {
  let read = null;
  let found = null;
  return (diff) => {
    if (diff === read) return found;
    read = diff;
    const files = diff ? parse(diff) : [];
    const sum = (part) => files.reduce((total, file) => total + file[part], 0);
    return (found = files.length ? { files: files.length, added: sum("added"), removed: sum("removed") } : null);
  };
}

export function slideIn({ inner, side, still }, show) {
  const before = inner.getBoundingClientRect().left;
  show();
  if (still) return;
  const moved = before - inner.getBoundingClientRect().left;
  if (moved) inner.animate([{ transform: `translateX(${moved}px)` }, { transform: "none" }], SLIDE);
  side.animate([{ opacity: 0, transform: "translateX(16px)" }, { opacity: 1, transform: "none" }], SLIDE);
}
