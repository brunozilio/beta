import { api, attempt, card as cardOf, mayOn, render, state } from "./app.js";
import { pendingAsk } from "./asking.js";
import { pendingDialog } from "./dialogs.js";
import { docOf } from "./diffs.js";
import { h, replace, toast } from "./dom.js";
import { drawingOpen } from "./drawing.js";
import { glyph } from "./glyphs.js";
import { acceptSaid, editsOf, emptied } from "./planedit.js";
import { sentBack } from "./pulls.js";
import { many, t } from "./words.js";

export function planWaits(card) {
  return Boolean(card) && card.planState === "pending" && card.state !== "running" && !pendingAsk(card) && !pendingDialog(card);
}

export function planOf(card) {
  return card.items.findLast((item) => item.kind === "plan") || null;
}

export function draftOn(card) {
  const { planning } = docOf(card.id);
  return planning && planning.item === planOf(card)?.id ? planning : null;
}

const unready = (card) => emptied(draftOn(card)) || drawingOpen(card, docOf(card.id).expanded);

export async function judge(id, choice, text = "") {
  const card = cardOf(id);
  const doc = docOf(id);
  if (!planWaits(card) || doc.judging || (choice === "accept" && unready(card))) return false;
  const comments = doc.comments || [];
  if (choice === "keep" && !text && !comments.length) return false;
  const edits = ["dismiss", "return"].includes(choice) ? {} : editsOf(draftOn(card));
  const body = choice === "keep" ? { choice, feedback: text, comments, ...edits } : { choice, ...edits };
  doc.judging = choice;
  render();
  const ask = () => attempt(() => api("POST", `/api/cards/${id}/plan`, body));
  try {
    const told = await (doc.settle && state.view.name === "inbox" ? doc.settle(ask) : ask());
    if (!told) return false;
    const now = cardOf(id);
    if (now && told.id === id) Object.assign(now, told);
    doc.comments = [];
    return true;
  } finally {
    doc.judging = false;
    render();
  }
}

async function check(id) {
  const doc = docOf(id);
  if (doc.checking) return;
  doc.checking = true;
  render();
  const told = await attempt(() => api("POST", `/api/cards/${id}/probe`));
  doc.checking = false;
  const now = cardOf(id);
  if (now && told?.id === id) Object.assign(now, told);
  if (told && !told.stuck) toast(t("The folder works now"));
  render();
}

export function stuckOf(card) {
  const kinds = { write: card.stuck?.write || "", run: card.stuck?.run || "" };
  return kinds.write || kinds.run ? kinds : null;
}

export function stuckSaid({ write, run }) {
  if (write && run) return t("Writing files and running commands were refused");
  return write ? t("Writing files was refused") : t("Running commands was refused");
}

function acceptButton(card, look, label) {
  const { judging } = docOf(card.id);
  return h(`button.btn.plan-yes.${look}`, { type: "button", disabled: Boolean(judging) || unready(card), "data-wait": judging === "accept", onclick: () => judge(card.id, "accept") }, label, h("kbd", {}, "Y"));
}

function changeButton(card, focus) {
  const { comments = [] } = docOf(card.id);
  if (comments.length) return h("button.btn.ghost", { type: "button", onclick: () => judge(card.id, "keep") }, many("Send {} comment", "Send {} comments", comments.length));
  return h("button.btn.ghost", { type: "button", onclick: focus }, t("Ask for a change"), h("kbd", {}, "N"));
}

function stuckBar(card, may, focus) {
  const doc = docOf(card.id);
  const found = stuckOf(card);
  const raw = h("div.stuck-raw", { tabindex: "0" }, [...new Set([found.write, found.run].filter(Boolean))].map((why) => h("p", {}, why)));
  const more = h("button.btn.ghost.stuck-more", { type: "button", onclick: () => ((doc.whole = !doc.whole), paint()) }, t("Details"));
  const paint = () => {
    raw.hidden = !doc.whole;
    more.setAttribute("aria-expanded", String(Boolean(doc.whole)));
  };
  paint();
  return h(
    "section.plan-bar.stuck",
    { role: "alert" },
    h("header", {}, glyph("fail"), h("strong", {}, t("The agent cannot work in this folder")), more),
    h("p", {}, `${stuckSaid(found)}. ${t("Accepted now, the work stops at once")}.`),
    raw,
    h(
      "div.plan-acts",
      {},
      may.drive ? h("button.btn.primary", { type: "button", disabled: Boolean(doc.checking), onclick: () => check(card.id) }, doc.checking ? t("Checking…") : t("Try again|verb")) : null,
      may.approve ? acceptButton(card, "ghost", t("Accept anyway")) : null,
      may.drive && doc.comments?.length ? changeButton(card, focus) : null,
      may.drive && sentBack(card) ? h("button.btn.ghost", { type: "button", onclick: () => judge(card.id, "return") }, t("Back to delivery")) : null,
    ),
  );
}

function returnButton(card) {
  return h("button.btn.primary", { type: "button", onclick: () => judge(card.id, "return") }, t("Back to delivery"));
}

export function planBar(card, may, focus) {
  const returns = may.drive && sentBack(card);
  if (stuckOf(card)) return stuckBar(card, may, focus);
  if (returns) return h("section.plan-bar", {}, h("span", {}, t("The plan is waiting for you")), h("div.plan-acts", {}, changeButton(card, focus), may.approve ? acceptButton(card, "ghost", acceptSaid(draftOn(card))) : null, returnButton(card)));
  return h("section.plan-bar", {}, h("span", {}, t("The plan is waiting for you")), h("div.plan-acts", {}, may.drive ? changeButton(card, focus) : null, may.approve ? acceptButton(card, "primary", acceptSaid(draftOn(card))) : null));
}

export function createPlanBar(focus) {
  const element = h("div.plan-slot", { hidden: true });
  let painted = "";

  function show(card) {
    const may = mayOn(card);
    const waits = planWaits(card) && (may.approve || may.drive);
    const doc = waits ? docOf(card.id) : null;
    const now = waits ? JSON.stringify([card.id, planOf(card)?.id, may, sentBack(card), card.stuck || null, doc.judging, doc.checking, doc.comments?.length, acceptSaid(draftOn(card)), unready(card)]) : "";
    if (now === painted) return;
    painted = now;
    element.hidden = !waits;
    replace(element, waits ? planBar(card, may, focus) : null);
  }

  return { element, show };
}
