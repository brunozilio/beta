import { ago, h, icon } from "./dom.js";
import { working } from "./glyphs.js";
import { brandOf, logo } from "./logos.js";
import { OFF } from "./modelgrid.js";
import { alone, modelLabel, offered, readingName } from "./models.js";
import { readingSaid } from "./pulls.js";
import { agentBusy } from "./stopping.js";
import { money, t } from "./words.js";

const READER = "board.review.reader";

export function readerOf(readers, kept) {
  return readers.includes(kept) ? kept : readers[0] || "";
}

export function keptReader(readers) {
  return readerOf(readers, localStorage.getItem(READER));
}

export function keepReader(model) {
  localStorage.setItem(READER, model);
}

function reviewerOf(card) {
  const chosen = card.tiers?.review?.model || "";
  return chosen !== OFF && offered(chosen) ? chosen : "";
}

export function keepAgain(card, doc, model) {
  doc.again = { opinion: card.opinion?.id, reviewer: reviewerOf(card), model };
}

export function againWith(card, doc) {
  const { opinion } = card;
  const reviewer = reviewerOf(card);
  const { again } = doc;
  if (again?.opinion === opinion.id && again.reviewer === reviewer && offeredTo(card, doc).includes(again.model)) return again.model;
  doc.again = null;
  if (reviewer && (alone(opinion) || opinion.review)) return reviewer;
  return doc.readers.includes(opinion.model) ? opinion.model : "";
}

export async function askedOnce(doc, paint, work) {
  if (doc.asked) return null;
  doc.asked = true;
  paint();
  try {
    return await work();
  } finally {
    doc.asked = false;
  }
}

export function offeredTo(card, doc) {
  const reviewer = card.opinion?.state === "failed" ? reviewerOf(card) : "";
  return reviewer && !doc.readers.includes(reviewer) ? [...doc.readers, reviewer] : doc.readers;
}

export function outdated(opinion, print) {
  return opinion?.state === "done" && Boolean(print) && opinion.print !== print;
}

export const waitingOf = (opinion) => (opinion?.state === "done" ? (opinion.findings || []).filter((each) => each.state === "open" && !each.gone) : []);

function meta(opinion) {
  const cost = Number(opinion.cost) || 0;
  const parts = [alone(opinion) ? "" : modelLabel(opinion.model), opinion.at ? ago(opinion.at) : "", cost ? money(cost) : ""];
  return h("p.rv-op-meta", { "data-tip": opinion.by?.name || null }, parts.filter(Boolean).join(" · "));
}

export function readerPick(onPick) {
  const label = t("Model for the second opinion");
  const pick = h("button.btn.ghost.rv-op-pick", { type: "button", "data-focus": "opinion:model", "aria-haspopup": "dialog", "aria-expanded": "false", "aria-label": label, "data-tip": label, onclick: () => onPick(pick) }, icon("down"));
  return pick;
}

function askRow(label, { card, readers, reader, busy, onAsk, pick }) {
  if (!reader) return null;
  const why = agentBusy(card);
  const blocked = Boolean(why || busy);
  const go = h(
    "button.btn.ghost.rv-op-go",
    { type: "button", "data-focus": "opinion:ask", "aria-disabled": blocked ? "true" : null, "aria-description": why || null, "data-tip": why || null, onclick: () => !blocked && onAsk(reader) },
    logo(brandOf(reader)),
    h("span", {}, label),
    h("small", {}, modelLabel(reader)),
  );
  if (readers.length < 2) return h("div.rv-op-ask", {}, go);
  return h("div.rv-op-ask", { role: "group", "aria-label": t("Second opinion") }, go, pick);
}

function frame(opinion, stale, ...inside) {
  return h(
    "section.rv-opinion",
    { "aria-label": readingName(opinion) },
    h("h2", {}, logo(brandOf(opinion.model)), readingName(opinion), stale ? h("span.rv-badge.rv-stale", {}, t("Outdated")) : null),
    meta(opinion),
    inside,
  );
}

export function opinionView(ctx) {
  const { opinion, drive, print, onStop } = ctx;
  if (!opinion) return drive ? askRow(t("Second opinion"), ctx) : null;
  if (opinion.state === "running") {
    return frame(
      opinion,
      false,
      h("div.rv-op-reading", {}, working(), h("span", {}, readingSaid(opinion)), drive ? h("button.btn.ghost", { type: "button", "data-focus": "opinion:stop", "aria-disabled": ctx.busy ? "true" : null, onclick: () => !ctx.busy && onStop() }, t("Stop")) : null),
    );
  }
  const again = drive ? askRow(t("Ask again"), ctx) : null;
  if (opinion.state === "failed") {
    const row = ctx.again ? askRow(t("Try again"), { ...ctx, reader: ctx.again }) : askRow(t("Second opinion"), ctx);
    return frame(opinion, false, h("p.rv-op-error", {}, opinion.error), drive ? row : null);
  }
  const stale = outdated(opinion, print);
  if (!stale) return null;
  return frame(opinion, true, again);
}
