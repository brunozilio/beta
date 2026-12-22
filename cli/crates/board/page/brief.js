import { h } from "./dom.js";
import { markdown } from "./md.js";
import { mark } from "./taskmarks.js";
import { t } from "./words.js";

export const CRITERIA = 20;
const PAUSE = 600;

const drafts = new Map();
const saving = new Map();
const writing = new Map();
const returned = new Set();

export function keptBriefs() {
  const now = [...writing].map(([id, text]) => [id, text()]);
  return [...new Map([...drafts, ...now])];
}

export function takeBriefs(kept) {
  for (const [id, brief] of kept) {
    drafts.set(id, brief);
    returned.add(id);
  }
}

export function briefOf(card) {
  return drafts.get(card?.id) || savedOf(card);
}

function savedOf(card) {
  const brief = card?.brief || {};
  const criteria = Array.isArray(brief.criteria) ? brief.criteria : [];
  return {
    problem: typeof brief.problem === "string" ? brief.problem : "",
    criteria: criteria.filter((one) => typeof one?.text === "string").map((one) => ({ text: one.text, done: one.done === true })),
  };
}

export function bounded(brief) {
  const criteria = brief.criteria.map((one) => ({ text: one.text.trim(), done: Boolean(one.done) })).filter((one) => one.text);
  return { problem: brief.problem.trim(), criteria };
}

export function same(one, other) {
  return JSON.stringify(bounded(one)) === JSON.stringify(bounded(other));
}

function editable(drive, hint, label) {
  return drive ? { contenteditable: "plaintext-only", spellcheck: "false", role: "textbox", "aria-label": label, "data-hint": hint } : {};
}

function criterionRow(one, drive, changed) {
  const box = h(
    `button.bf-box${one.done ? ".done" : ""}`,
    { type: "button", disabled: !drive, "aria-pressed": String(one.done), "aria-label": t("Done|criterion") },
    mark(one.done ? "done" : "box"),
  );
  const text = h("span.bf-text", editable(drive, t("Acceptance criterion"), t("Acceptance criterion")), one.text);
  box.addEventListener("click", () => {
    one.done = !one.done;
    box.classList.toggle("done", one.done);
    box.setAttribute("aria-pressed", String(one.done));
    box.replaceChildren(mark(one.done ? "done" : "box"));
    changed(true);
  });
  return h(`li${one.done ? ".done" : ""}`, {}, box, text);
}

function read(doc, criteria) {
  const problem = doc.querySelector(".bf-problem")?.textContent ?? "";
  const texts = [...doc.querySelectorAll(".bf-text")].map((each) => each.textContent ?? "");
  return { problem, criteria: texts.map((text, at) => ({ text, done: Boolean(criteria[at]?.done) })) };
}

export function briefDoc(card, { drive = false, onSave } = {}) {
  const brief = briefOf(card);
  const criteria = brief.criteria.map((one) => ({ ...one }));
  if (drive && criteria.length < CRITERIA) criteria.push({ text: "", done: false });
  let timer = 0;
  let last = returned.has(card?.id) ? savedOf(card) : brief;
  const doc = h(`div.bf-doc${drive ? ".draft" : ""}`);
  const save = (now) => {
    clearTimeout(timer);
    if (!drive || !onSave) return;
    const send = () => {
      writing.delete(card.id);
      const wanted = read(doc, criteria);
      if (same(wanted, last)) return;
      last = wanted;
      drafts.set(card.id, wanted);
      const sent = Promise.resolve(onSave(bounded(wanted))).then((saved) => {
        if (saved && drafts.get(card.id) === wanted) drafts.delete(card.id);
        if (saving.get(card.id) === sent) saving.delete(card.id);
      });
      saving.set(card.id, sent);
    };
    if (now) send();
    else {
      writing.set(card.id, () => read(doc, criteria));
      timer = setTimeout(send, PAUSE);
    }
  };
  const problem = h("p.bf-problem", editable(drive, t("What should change, and why?"), t("Problem")), brief.problem);
  const list = h("ul.bf-criteria", { "aria-label": t("Acceptance criteria") });
  const add = (one) => list.append(criterionRow(one, drive, save));
  criteria.forEach(add);
  doc.append(problem, list);
  if (!drive) return brief.problem || brief.criteria.length ? doc : null;
  if (returned.delete(card.id)) save(false);
  doc.addEventListener("input", () => save(false));
  doc.addEventListener("focusout", (event) => {
    if (!doc.contains(event.relatedTarget)) save(true);
  });
  doc.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.shiftKey || event.isComposing) return;
    if (event.metaKey || event.ctrlKey) return;
    event.preventDefault();
    const fields = [...doc.querySelectorAll("[contenteditable]")];
    const at = fields.indexOf(event.target);
    if (at < 0) return;
    if (at === fields.length - 1 && event.target.textContent.trim() && criteria.length < CRITERIA) {
      const fresh = { text: "", done: false };
      criteria.push(fresh);
      add(fresh);
    }
    doc.querySelectorAll("[contenteditable]")[at + 1]?.focus();
  });
  return doc;
}

export function wholeBrief(card, options = {}) {
  const doc = briefDoc(card, options);
  if (!doc || !card.description || card.source === "jira") return doc;
  return h("div.bf-whole", {}, h("div.tl-doc.prose", { html: markdown(card.description) }), doc);
}

export function briefSettled(id) {
  return saving.get(id);
}
