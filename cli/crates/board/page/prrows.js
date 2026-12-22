import { h, ago } from "./dom.js";
import { avatar } from "./avatar.js";
import { delta } from "./diffblock.js";
import { glyph } from "./glyphs.js";
import { mark } from "./taskmarks.js";
import { around, t } from "./words.js";

const EVENTS = {
  opened: { glyph: "pull", tone: "pr-open", lead: () => t("Opened") },
  reviewed: { glyph: "eye", tone: "", lead: () => t("Reviewed") },
  approved: { glyph: "check", tone: "", lead: () => t("Approved") },
  merged: { glyph: "merged", tone: "pr-merged", lead: () => t("Merged") },
  deployed: { icon: () => glyph("out"), tone: "pr-open", lead: (item) => around("Deployed to {}", place(item)) },
  deployFailed: { icon: () => glyph("fail"), tone: "pr-bad", lead: (item) => around("Deploy failed on {}", place(item)) },
};

export function webLink(url) {
  return typeof url === "string" && /^https?:\/\/[^\s"<>\\`]+$/.test(url) ? url : "";
}

function place(item) {
  const name = String(item.environment || "");
  const href = webLink(item.url);
  return href ? h("a.pr-place", { href, target: "_blank", rel: "noopener noreferrer" }, name) : name;
}

function numbered(item) {
  return item.number !== undefined && item.number !== null && item.number !== "" ? `#${item.number}` : "";
}

function row({ glyph, icon, tone, lead, code, dim, aside, hint }) {
  return h(
    `div.tl-row${tone === "wait" ? ".wait" : ""}`,
    { title: hint || null },
    h(`span.tl-i${tone ? `.${tone}` : ""}`, {}, icon ? icon() : mark(glyph)),
    h("span.tl-what", {}, h("span.tl-lead", {}, lead), code ? h("span.code", {}, code) : null, dim ? h("span.tl-dim", {}, dim) : null),
    aside || null,
  );
}

export function pullSide(item, people = []) {
  if (item.event === "opened") return Number.isFinite(Number(item.added)) ? delta(Number(item.added) || 0, Number(item.removed) || 0) : null;
  if (item.by?.name) return avatar(item.by, { tag: "span.avatar.pr-who", people, label: true });
  if (["merged", "deployed", "deployFailed"].includes(item.event) && item.at) return h("span.tl-side", {}, ago(item.at));
  return null;
}

export function pullRow(item, ctx = {}) {
  const spec = EVENTS[item?.event];
  if (!spec) return null;
  const code = item.event === "opened" || item.event === "merged" ? numbered(item) : "";
  const aside = pullSide(item, ctx.people?.() || []);
  return h("div.tl-step", {}, row({ glyph: spec.glyph, icon: spec.icon, tone: spec.tone, lead: spec.lead(item), code, dim: item.repo || "", aside, hint: item.url || "" }));
}

export function ready(card) {
  const pull = card?.pull;
  return Boolean(pull && pull.state === "OPEN" && card.column === "review" && card.state !== "running");
}

function checks(pull) {
  const total = Number(pull.checksTotal) || 0;
  const passed = Number(pull.checksPassed) || 0;
  if (!total && !pull.checks) return null;
  const tone = pull.checks === "failing" ? ".bad" : pull.checks === "passing" ? ".ok" : "";
  const said = total ? `${passed}/${total}` : pull.checks === "failing" ? t("Checks failing") : pull.checks === "pending" ? t("Checks running") : t("Checks passing");
  return h(`span.pr-checks${tone}`, {}, pull.checks === "passing" ? mark("check", 14) : null, said);
}

export function readyRow(card, { onReview } = {}) {
  if (!ready(card)) return null;
  const pull = card.pull;
  const line = h(
    "div.pr-line",
    {},
    h("span.pr-num", {}, mark("pull", 14), numbered(pull)),
    delta(Number(pull.additions) || Number(card.added) || 0, Number(pull.deletions) || Number(card.removed) || 0),
    checks(pull),
  );
  const review = onReview ? h("button.btn.primary.pr-review", { type: "button", onclick: () => onReview() }, t("Review"), h("kbd", {}, "↵")) : null;
  return h("div.tl-step.pr-ready", { "data-item": `ready-${pull.number}:0` }, row({ glyph: "wait", tone: "wait", lead: t("Changes ready") }), h("div.inset.pr-body", {}, line, review ? h("div.pr-acts", {}, review) : null));
}
