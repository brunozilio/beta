import { card as cardOf, render } from "./app.js";

const SLOW = 1000;
const held = new Map();
const turns = new Map();

const named = () => [...crypto.getRandomValues(new Uint8Array(16))].map((each) => each.toString(16).padStart(2, "0")).join("");
const spoken = (item) => (item.kind === "user" ? item.text : item.kind === "verdict" ? item.said : null);
const times = (card, text) => (card?.items || []).filter((item) => spoken(item) === text).length;

function arrived(card, entry) {
  const there = (each) => each.id === entry.id;
  return Boolean((card.items || []).some(there) || (card.queued || []).some(there) || (entry.text && times(card, entry.text) > entry.before));
}

export const unsent = (card) => (held.get(card?.id) || []).filter((entry) => !arrived(card, entry));

export const inQueue = (card) => unsent(card).filter((entry) => entry.queued && !entry.failed);

export const inTalk = (card) => unsent(card).filter((entry) => !entry.queued || entry.failed);

export function unsentTexts() {
  const left = [...held.keys()].flatMap((task) => (cardOf(task) ? unsent(cardOf(task)) : held.get(task)).map((entry) => [task, entry.text]));
  return left.filter(([, text]) => text.trim());
}

function drop(task, entry) {
  const left = (held.get(task) || []).filter((each) => each !== entry);
  if (left.length) held.set(task, left);
  else held.delete(task);
}

function told(task, answer) {
  const now = cardOf(task);
  if (now && answer?.id === task && (answer.updatedAt || 0) >= (now.updatedAt || 0)) Object.assign(now, answer);
}

async function go(task, entry) {
  const card = cardOf(task);
  Object.assign(entry, { failed: false, slow: false, queued: card?.state === "running", before: times(card, entry.text) });
  const timer = setTimeout(() => {
    entry.slow = true;
    render();
  }, SLOW);
  const work = () => entry.work(entry.id);
  const before = turns.get(task);
  const turn = before ? before.then(work) : work();
  const over = turn.catch(() => null);
  turns.set(task, over);
  render();
  const answer = await over;
  clearTimeout(timer);
  if (turns.get(task) === over) turns.delete(task);
  if (answer) {
    told(task, answer);
    drop(task, entry);
  } else entry.failed = true;
  render();
}

export function sendShown(task, { text, images = [], work, back }) {
  const entry = { id: named(), text, images, work };
  entry.again = () => entry.failed && go(task, entry);
  entry.edit = () => {
    drop(task, entry);
    render();
    back();
  };
  held.set(task, [...(held.get(task) || []), entry]);
  return go(task, entry);
}
