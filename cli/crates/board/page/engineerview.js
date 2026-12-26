import { h, icon, ago } from "./dom.js";
import { countOf } from "./figures.js";
import { glyph } from "./glyphs.js";
import { many, money, t } from "./words.js";

const GROUPS = [
  { id: "working", name: () => t("Now") },
  { id: "line", name: () => t("In the queue") },
  { id: "closed", name: () => t("Closed|cases") },
];
export const SHOWN = 10;

export const mine = (card) => Boolean(card.engineer) && card.column !== "done" && ["idle", "waiting", "failed"].includes(card.state);

export const waitingOn = (cards) => cards.filter((card) => mine(card) && !card.lane).length;

export function titleOf(it) {
  if (it.said) return it.said.title;
  return it.kind === "loop" ? t("{} repeats and does not move on", it.tool) : t("{} fails", it.tool);
}

export function nextOf(card) {
  if (!card || card.state !== "idle") return "open";
  const pull = card.pull;
  if (!pull) return card.added || card.removed ? "approve" : "none";
  if (pull.state !== "OPEN" || pull.files === 0) return "open";
  if (pull.mergeable === "CONFLICTING" || pull.checks === "failing") return "open";
  return pull.checks === "pending" || pull.mergeable === "UNKNOWN" ? "wait" : "merge";
}

function mark(phase, state) {
  if (phase === "working") return h("span.eng-mark", {}, h("i.eng-live", { "aria-hidden": "true" }));
  const name = { yours: "wait", line: "radio", closed: state === "dismissed" ? "cross" : "check" }[phase];
  return h(`span.eng-mark.${phase}`, {}, glyph(name));
}

function button(look, label, run, more = {}) {
  return h(`button.btn${look}`, { type: "button", onclick: run, ...more }, label);
}

function facts(card) {
  if (!card || (!card.added && !card.removed)) return null;
  const tests = card.tests && card.tests.ok !== undefined ? h(`span.${card.tests.ok ? "add" : "del"}`, {}, glyph(card.tests.ok ? "check" : "cross", 14), t("Tests")) : null;
  return h("span.eng-facts", {}, h("span.add", {}, `+${countOf(card.added || 0)}`), h("span.del", {}, `−${countOf(card.removed || 0)}`), tests);
}

function actsOf(it, card, acts, busy) {
  const off = { disabled: busy };
  const main = {
    approve: () => button(".primary", t("Approve"), () => acts.approve(it), off),
    merge: () => button(".primary", t("Merge #{}", card.pull.number), () => acts.merge(it), off),
    wait: () => button(".primary", t("Checks running"), null, { disabled: true }),
    open: () => button(".primary", t("Open task"), () => acts.open(it)),
    none: () => null,
  }[nextOf(card)]();
  const change = nextOf(card) === "open" ? null : button("", t("Ask for a change"), () => acts.open(it));
  return [main, change, button(".ghost", t("Dismiss"), () => acts.dismiss(it), off)];
}

export function focused({ it, card, at, all }, acts, busy) {
  const pager = all > 1 ? h("span.eng-pager", {}, h("button.icon-btn", { type: "button", "aria-label": t("Previous case"), onclick: () => acts.step(-1) }, icon("left")), `${at + 1}/${all}`, h("button.icon-btn", { type: "button", "aria-label": t("Next case"), onclick: () => acts.step(1) }, icon("right"))) : null;
  const side = (look, name, label, words) => h(`div.${look}`, {}, h("small", {}, glyph(name, 14), label), h("p", {}, words));
  const told = it.said ? h("div.eng-change", {}, side("today", "cross", t("Today"), it.said.today), icon("right"), side("fixed", "check", t("With the fix"), it.said.fixed)) : h("pre.eng-why", { tabindex: "0" }, it.why);
  return h("article.eng-case", {}, h("p.eng-by", {}, glyph("tool"), h("b", {}, it.tool), many("{} time", "{} times", it.times), pager), h("h2", {}, titleOf(it)), told, h("div.eng-acts", {}, actsOf(it, card, acts, busy), facts(card)));
}

export function clear() {
  return h("div.in-clear", {}, h("span.in-pile", { "aria-hidden": "true" }, h("i"), h("i"), h("i", {}, h("b", {}, glyph("check")), h("u"))), h("h3", {}, t("All clear")));
}

function row(it, opened, acts, busy) {
  const on = opened === it.key;
  const line = h("button.eng-row", { type: "button", "data-keep": it.key, "aria-expanded": String(on), onclick: () => acts.unfold(it) }, mark(it.phase, it.state), h("span", {}, titleOf(it)), h("em", {}, it.times > 1 ? `${countOf(it.times)}×` : ago(it.last)));
  if (!on) return line;
  const off = { disabled: busy };
  const buttons = {
    working: () => [button("", t("Open task"), () => acts.open(it)), button(".ghost", t("Stop"), () => acts.dismiss(it), off)],
    line: () => [button("", t("Start now"), () => acts.start(it), off), button(".ghost", t("Dismiss"), () => acts.dismiss(it), off)],
    closed: () => [it.card ? button("", t("Open task"), () => acts.open(it)) : null, button(it.card ? ".ghost" : "", t("Reopen"), () => acts.start(it), off)],
  }[it.phase]();
  return [line, h("div.eng-more", {}, h("pre.eng-why", { tabindex: "0" }, it.why), h("div.eng-acts", {}, buttons))];
}

export function lists(cases, { opened, whole }, acts, busy) {
  return GROUPS.map(({ id, name }) => {
    const all = cases.filter((it) => it.phase === id);
    if (!all.length) return null;
    const shown = whole.has(id) ? all : all.slice(0, SHOWN);
    return h("section", { "aria-label": name() }, h("h3.eng-group", {}, name()), shown.map((it) => row(it, opened, acts, busy)), shown.length < all.length ? button(".ghost", t("Show more"), () => acts.more(id)) : null);
  });
}

export function head({ paused, spent, limit }, turn, busy) {
  return [h("span.meta", {}, t("{} of {} in 24 h", money(spent), money(limit))), h("button.btn.ghost", { type: "button", disabled: busy, onclick: turn }, glyph(paused ? "play" : "pause"), paused ? t("Resume") : t("Pause"))];
}
