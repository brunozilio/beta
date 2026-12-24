import { api, attempt, mayOn, render } from "./app.js";
import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { preview } from "./preview.js";
import { fill } from "./slots.js";
import { t } from "./words.js";

const TOOL = "DrawScreen";
const LETTERS = "ABC";
const kept = new Map();
let sending = false;

const isDrawing = (item) => item.kind === "tool" && item.name === TOOL;

const standing = (item) => isDrawing(item) && item.input?.drawing && !(item.status === "failed" && item.ok === false);

export function drawingOf(card) {
  return card?.items.findLast(standing) || null;
}

const redo = (item, at) => `redo:${item.id}:${at}`;
const planning = (card) => ["backlog", "planning"].includes(card.column);

function currentOf(item, again) {
  const { picks, decisions, left } = item.input;
  const reopened = decisions.findIndex((_decision, at) => again.has(redo(item, at)));
  if (reopened >= 0) return reopened;
  return left ? -1 : picks.findIndex((pick) => pick === null);
}

const asked = (card, item) => card.items.some((each) => each.kind === "ask" && each.status === "pending" && each.drawing === item.id);

export function drawingOpen(card, again) {
  const item = drawingOf(card);
  if (!item || !planning(card)) return false;
  const at = currentOf(item, again);
  return at >= 0 && (item.input.picks[at] !== null || asked(card, item));
}

export function composed(drawing, picks) {
  return drawing.decisions.reduce((screen, { name, options }, at) => screen.split(`{{${name}}}`).join((options[picks[at]] || options[0]).html), drawing.screen);
}

function load(card, name) {
  const found = kept.get(name);
  if (found) return found.drawing;
  const entry = { drawing: null };
  kept.set(name, entry);
  attempt(() => api("GET", `/api/cards/${card.id}/drawing?name=${encodeURIComponent(name)}`)).then((drawing) => {
    if (!drawing) return kept.delete(name);
    entry.drawing = drawing;
    render(true);
  });
  return null;
}

function shown(card, item, picks, label) {
  const { drawing, width, height } = item.input;
  const found = load(card, drawing);
  return found ? preview(composed(found, picks), { label, width, height }) : h("span.preview.blank", { style: { aspectRatio: `${width} / ${height}` } });
}

async function pick(card, item, [decision, option], { again, settle }) {
  const { picks } = item.input;
  const last = picks.every((each, at) => at === decision || each !== null);
  again.delete(redo(item, decision));
  if (sending || picks[decision] === option) return render(true);
  sending = true;
  const run = () => attempt(() => api("POST", `/api/cards/${card.id}/drawing`, { item: item.id, decision, option }));
  try {
    const told = await (last && settle ? settle(run) : run());
    if (told?.id === card.id) Object.assign(card, told);
  } finally {
    sending = false;
    render(true);
  }
}

const mayPick = (card, item) => mayOn(card).approve && (item.status === "running" || mayOn(card).drive);

export function drawingKey(card, key, again, settle = null) {
  const item = drawingOf(card);
  const at = item && planning(card) ? currentOf(item, again) : -1;
  const option = LETTERS.toLowerCase().indexOf(key);
  if (at < 0 || option < 0 || !item.input.decisions[at].options[option] || !mayPick(card, item)) return false;
  pick(card, item, [at, option], { again, settle });
  return true;
}

function enlarge(node) {
  const { width, height } = node.input;
  const box = h("dialog.draw-large", { "aria-label": t("Screen") }, h("button", { type: "button", "aria-label": t("Close"), style: { "--ratio": String(width / height) }, onclick: () => box.close() }, shown(node.card, { input: node.input }, node.input.picks, t("Screen"))));
  box.addEventListener("keydown", (event) => event.stopPropagation());
  box.addEventListener("click", (event) => event.target === box && box.close());
  box.addEventListener("close", () => box.remove());
  document.body.append(box);
  box.showModal();
}

function line(card, item, at, { again }) {
  const { decisions, picks } = item.input;
  const words = [glyph("check"), h("span", {}, decisions[at].name), h("b", {}, decisions[at].options[picks[at]])];
  const change = () => {
    for (const [each] of decisions.entries()) again.delete(redo(item, each));
    again.add(redo(item, at));
    render(true);
  };
  if (!planning(card) || !mayPick(card, item) || decisions[at].options.length < 2) return h("p.draw-done", {}, words);
  return h("button.draw-done", { type: "button", onclick: change }, words);
}

function choices(card, item, at, held) {
  const { decisions, picks } = item.input;
  const { name, options } = decisions[at];
  const each = (option, index) =>
    h(
      `button.draw-opt${picks[at] === index ? ".on" : ""}`,
      { type: "button", disabled: !mayPick(card, item), "aria-pressed": String(picks[at] === index), onclick: () => pick(card, item, [at, index], held) },
      shown(card, item, picks.with(at, index), option),
      h("b", {}, h("kbd", {}, LETTERS[index]), option),
    );
  return h("section.draw-ask", { "aria-label": name }, h("p", {}, name), h("div.draw-three", {}, options.map(each)));
}

export function drawingView(card, item, held) {
  const { picks, left } = item.input;
  const at = planning(card) ? currentOf(item, held.again) : -1;
  const settled = picks.flatMap((pick, index) => (pick === null || index === at ? [] : [line(card, item, index, held)]));
  const whole = at < 0 && !left && !picks.includes(null);
  if (!settled.length && at < 0) return null;
  return h(
    `div.drawing${at < 0 ? "" : ".wide"}`,
    {},
    settled.length ? h("div.draw-lines", {}, settled) : null,
    at < 0 ? null : choices(card, item, at, held),
    whole ? h("button.draw-whole", { type: "button", "aria-label": t("Open {} larger", t("Screen")), onclick: () => enlarge({ card, input: item.input }) }, shown(card, item, picks, t("Screen"))) : null,
  );
}

const latest = (card, item) => drawingOf(card)?.id === item.id;

fill("drawing-key", ({ card, item }) => latest(card, item) && [planning(card), mayPick(card, item), Boolean(load(card, item.input.drawing))].join());
fill("drawing", ({ card, item, again }) => latest(card, item) && drawingView(card, item, { again }));
