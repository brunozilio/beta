import { ago, h, icon } from "./dom.js";
import { working } from "./glyphs.js";
import { brand } from "./brand.js";
import { brandOf, logo } from "./logos.js";
import { modelLabel } from "./models.js";
import { agentBusy } from "./stopping.js";
import { many, money, t } from "./words.js";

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

export function outdated(opinion, print) {
  return opinion?.state === "done" && Boolean(print) && opinion.print !== print;
}

export function agreement(opinion, clusters, files) {
  const units = clusters.length ? clusters.map((cluster) => cluster.files.map((file) => file.path)) : files.map((file) => [file.path]);
  const doubted = new Set([...(opinion.findings || []).map((each) => each.path), ...(opinion.skipped || [])]);
  return { agreed: units.filter((paths) => !paths.some((path) => doubted.has(path))).length, all: units.length };
}

export function verdictOf(opinion, { clusters, files, stale }) {
  if (stale) return "";
  if (opinion.left) return "";
  if (!opinion.findings?.length && !opinion.skipped?.length) return t("No disagreement");
  const { agreed, all } = agreement(opinion, clusters, files);
  return clusters.length ? t("Agrees on {} of {} clusters", agreed, all) : t("Agrees on {} of {} files", agreed, all);
}

export function fateOf(finding, threads) {
  if (finding.state !== "sent") return "";
  const thread = threads.find((each) => each.id === finding.thread);
  if (thread?.resolved) return t("Resolved");
  return thread && Number(thread.rev) > Number(thread.sent || 0) ? t("In the notes") : t("Sent");
}

function meta(opinion) {
  const cost = Number(opinion.cost) || 0;
  const parts = [modelLabel(opinion.model), opinion.at ? ago(opinion.at) : "", cost ? money(cost) : ""];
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

function findingView(finding, { drive, threads, busy, onReveal, onFinding }) {
  const fate = fateOf(finding, threads);
  const open = finding.state === "open";
  const act = (name) => () => !busy && onFinding(finding, name);
  const gone = finding.gone && open;
  const changed = gone ? h("span.rv-badge.rv-stale", {}, t("Changed since")) : null;
  const row = drive && open
    ? h(
        "div.rv-op-row",
        {},
        changed || h("button.btn", { type: "button", "data-focus": `opinion:fix:${finding.id}`, "aria-disabled": busy ? "true" : null, onclick: act("fix") }, t("Ask {} to fix", brand.title)),
        h("button.btn.ghost", { type: "button", "data-focus": `opinion:ignore:${finding.id}`, "aria-disabled": busy ? "true" : null, onclick: act("ignore") }, t("Ignore")),
      )
    : null;
  return h(
    `li.rv-op-item${open && !gone ? ".open" : ""}`,
    {},
    h(
      "button.rv-op-find",
      { type: "button", "data-focus": `opinion:${finding.id}`, onclick: () => onReveal(finding) },
      h("strong", {}, finding.title),
      h("span.rv-op-at", { "data-tip": finding.path }, `${finding.path.split("/").pop()}:${finding.line}`),
      finding.detail ? h("span", {}, finding.detail) : null,
    ),
    drive ? null : changed,
    fate ? h("p.rv-op-fate", {}, icon("check"), fate) : null,
    row,
  );
}

function notes(opinion) {
  const left = opinion.findings?.length ? 0 : Number(opinion.left) || 0;
  const skipped = opinion.skipped || [];
  return [
    left ? h("p.rv-op-note", {}, many("{} point fell outside the changes", "{} points fell outside the changes", left)) : null,
    skipped.length ? h("p.rv-op-note", { "data-tip": skipped.slice(0, 8).join("\n") }, many("{} file too big to read", "{} files too big to read", skipped.length)) : null,
  ];
}

function frame(opinion, stale, ...inside) {
  return h(
    "section.rv-opinion",
    { "aria-label": t("Second opinion") },
    h("h2", {}, logo(brandOf(opinion.model)), t("Second opinion"), stale ? h("span.rv-badge.rv-stale", {}, t("Outdated")) : null),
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
      h("div.rv-op-reading", {}, working(), h("span", {}, t("Reading the changes…")), drive ? h("button.btn.ghost", { type: "button", "data-focus": "opinion:stop", "aria-disabled": ctx.busy ? "true" : null, onclick: () => !ctx.busy && onStop() }, t("Stop")) : null),
    );
  }
  const again = drive ? askRow(t("Ask again"), ctx) : null;
  const same = ctx.readers.includes(opinion.model) ? { ...ctx, reader: opinion.model } : ctx;
  if (opinion.state === "failed" && drive) return frame(opinion, false, h("p.rv-op-error", {}, opinion.error), askRow(t("Try again"), same));
  if (opinion.state === "failed") return frame(opinion, false, h("p.rv-op-error", {}, opinion.error), again);
  const stale = outdated(opinion, print);
  const said = verdictOf(opinion, { ...ctx, stale });
  const found = (opinion.findings || []).filter((each) => each.state !== "ignored");
  return frame(
    opinion,
    stale,
    said ? h("p.rv-op-said", {}, said) : null,
    found.length ? h("ul.rv-op-list", {}, found.map((each) => findingView(each, ctx))) : null,
    notes(opinion),
    stale ? again : null,
  );
}
