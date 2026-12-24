import { ago, h } from "./dom.js";
import { brand, LOGO } from "./brand.js";
import { glyph, working } from "./glyphs.js";
import { brandOf, logo } from "./logos.js";
import { coded } from "./memory.js";
import { modelLabel } from "./models.js";
import { many, t } from "./words.js";

const AGENT = "agent";

export const byAgent = (comment) => comment?.from === AGENT;
export const byModel = (comment) => Boolean(comment?.from) && !byAgent(comment);

export function writerFace(comment, look = "") {
  if (byAgent(comment)) return h(`span.avatar.fc-face.own${look}`, { "aria-hidden": "true" }, h("img", { src: LOGO, alt: "" }));
  return h(`span.avatar.fc-face${look}`, { "aria-hidden": "true", "data-brand": brandOf(comment.from) }, logo(brandOf(comment.from)));
}

export const writerName = (comment) => (byAgent(comment) ? brand.title : modelLabel(comment.from));

export function writerText(comment) {
  const [title, ...detail] = String(comment.text).split("\n");
  if (!byModel(comment)) return h("p.rv-cm-text", {}, coded(comment.text));
  return [h("h4.fc-title", {}, coded(title)), detail.length ? h("p.fc-detail", {}, coded(detail.join("\n"))) : null];
}

export function fateOf(finding, threads, running = false) {
  if (finding.state !== "sent") return finding.state === "open" && finding.gone ? "gone" : finding.state;
  const thread = threads.find((each) => each.id === finding.thread);
  if (!thread) return "sent";
  if (thread.resolved) return "resolved";
  if (Number(thread.rev) > Number(thread.sent || 0)) return "noted";
  if (byAgent(thread.comments?.at(-1))) return "answered";
  return running ? "fixing" : "sent";
}

export function findingThreads(card) {
  const { opinion } = card || {};
  if (opinion?.state !== "done") return [];
  const open = (opinion.findings || []).filter((each) => each.state === "open");
  return open.map((finding) => ({ id: `finding:${finding.id}`, finding, path: finding.path, side: finding.side, line: finding.line, code: finding.code, outdated: Boolean(finding.gone), comments: [{ id: finding.id, from: opinion.model, at: opinion.at, text: finding.title }] }));
}

export const threadsOf = (card) => [...(card?.threads || []), ...findingThreads(card)];

export function reviewOf(card) {
  const { opinion, items = [] } = card;
  if (opinion?.state !== "done" || !opinion.id || items.some((item) => item.kind === "review" && item.opinion === opinion.id)) return null;
  return { ...opinion, id: `review-${opinion.id}`, kind: "review", opinion: opinion.id, skipped: (opinion.skipped || []).length };
}

function button(label, finding, name, { busy, onFinding }, look = "") {
  return h(`button.btn${look}`, { type: "button", "data-focus": `finding:${name}:${finding.id}`, "aria-disabled": busy ? "true" : null, onclick: () => !busy && onFinding(finding, name) }, label);
}

function acts(finding, ctx, { quiet, field = null }) {
  if (finding.state === "ignored") return h("div.fc-acts", {}, h("span.fc-state", {}, t("Ignored")), ctx.drive ? button(t("Undo"), finding, "restore", ctx, ".ghost") : null);
  if (finding.state !== "open") return null;
  const gone = finding.gone ? h("span.rv-badge.rv-stale", {}, t("Changed since")) : null;
  if (!ctx.drive) return gone ? h("div.fc-acts", {}, gone) : null;
  return h("div.fc-acts", {}, finding.gone ? null : field, gone || button(t("Fix|verb"), finding, "fix", ctx, quiet ? ".ghost" : ""), button(t("Ignore"), finding, "ignore", ctx, ".ghost"));
}

const FATES = {
  sent: () => h("p.fc-state", {}, t("Sent")),
  noted: () => h("p.fc-state", {}, t("In the notes")),
  fixing: () => h("p.fc-state", { role: "status" }, working(), t("Fixing…")),
};

const when = (at) => (at ? h("time", { datetime: new Date(at).toISOString() }, ago(at)) : null);

function answer(comment, resolved, { face }) {
  const own = byAgent(comment) || byModel(comment);
  const name = own ? writerName(comment) : comment.by?.name || t("Someone");
  return h(
    "div.fc-re",
    {},
    own ? writerFace(comment, ".small") : face(comment.by),
    h("div", {}, h("p.fc-who", {}, h("b", {}, name), when(comment.at), resolved ? h("span.fc-ok", {}, glyph("check", 14), t("Resolved")) : null), h("p.fc-said", {}, coded(comment.text))),
  );
}

function answers(finding, threads, ctx) {
  const thread = finding.state === "sent" ? threads.find((each) => each.id === finding.thread) : null;
  const said = (thread?.comments || []).slice(1);
  const last = said.findLastIndex(byAgent);
  return [said.map((comment, at) => answer(comment, Boolean(thread.resolved) && at === last, ctx)), thread?.resolved && last < 0 ? h("p.fc-state", {}, h("span.fc-ok", {}, glyph("check", 14), t("Resolved"))) : null];
}

function point(finding, item, ctx) {
  const { threads, latest, running, onReveal } = ctx;
  const fate = fateOf(finding, threads, running);
  return h(
    `li.fc-point${finding.state === "ignored" ? ".off" : ""}`,
    {},
    heading(finding),
    finding.detail ? h("p.fc-detail", {}, coded(finding.detail)) : null,
    h("button.fc-at", { type: "button", "data-focus": `finding:at:${item.id}:${finding.id}`, "data-tip": finding.path, onclick: () => onReveal(finding) }, `${finding.path.split("/").pop()}:${finding.line}`),
    answers(finding, threads, ctx),
    FATES[fate]?.() || null,
    latest ? acts(finding, ctx, { quiet: true }) : null,
  );
}

function heading(finding) {
  const known = typeof finding.serious === "boolean";
  return h("h4.fc-title", {}, coded(finding.title), known ? h(`span.rv-badge.fc-weight${finding.serious ? ".serious" : ""}`, {}, finding.serious ? t("Serious") : t("Minor")) : null);
}

function left(item) {
  const outside = Number(item.left) || 0;
  return outside ? h("p.fc-state", {}, many("{} point fell outside the changes", "{} points fell outside the changes", outside)) : null;
}

export function reviewComment(item, ctx) {
  const findings = item.findings || [];
  const waiting = findings.filter((each) => each.state === "open" && !each.gone).length;
  const whole = !Number(item.left) && !Number(item.skipped);
  const said = findings.length ? many("I found {} point in the changes", "I found {} points in the changes", findings.length) : whole ? t("I found nothing to fix") : t("I read only part of the changes");
  const all = ctx.latest && ctx.drive && waiting > 1 ? h("div.fc-foot", {}, h("button.btn.primary", { type: "button", "data-focus": "finding:all", "aria-disabled": ctx.busy ? "true" : null, onclick: () => !ctx.busy && ctx.onAll() }, t("Fix all {}", waiting))) : null;
  return h(
    "div.tl-step.fc",
    {},
    writerFace({ from: item.model }),
    h(
      "div.fc-body",
      {},
      h("p.fc-who", {}, h("b", {}, modelLabel(item.model)), h("span", {}, t("Reviewer")), when(item.at)),
      h("p.fc-lead", {}, said),
      findings.length ? h("div.fc-set", {}, h("ul", {}, findings.map((each) => point(each, item, ctx))), all) : null,
      left(item),
      item.stopped ? h("p.fc-state", {}, t("Stopped after {} rounds", item.stopped)) : null,
    ),
  );
}

export function findingView(thread, ctx) {
  const { finding } = thread;
  const field = h("input.rv-reply", {
    value: ctx.drafts.get(thread.id) || "",
    placeholder: t("Reply"),
    "aria-label": t("Reply"),
    enterkeyhint: "send",
    "data-focus": `reply:${thread.id}`,
    oninput: (event) => ctx.drafts.set(thread.id, event.target.value),
    onkeydown: (event) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        event.target.blur();
      }
      if (event.key !== "Enter" || event.isComposing || !field.value.trim()) return;
      event.preventDefault();
      ctx.onFinding(finding, "reply", field.value.trim());
    },
  });
  const [comment] = thread.comments;
  return h(
    "div.rv-thread.fc-thread",
    { id: `rv-thread-${thread.id}` },
    h("div.rv-cm", {}, writerFace(comment), h("div.rv-cm-body", {}, h("p.rv-cm-meta", {}, h("b", {}, writerName(comment)), h("span.rv-from", {}, t("Reviewer")), when(comment.at)), heading(finding), finding.detail ? h("p.fc-detail", {}, coded(finding.detail)) : null)),
    acts(finding, ctx, { quiet: false, field }),
  );
}
