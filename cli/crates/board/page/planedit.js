import { h } from "./dom.js";
import { detail, led, lead, rest } from "./planparts.js";
import { outlineOf } from "./planview.js";
import { mark } from "./taskmarks.js";
import { many, t } from "./words.js";

export const LONGEST = 400;
export const MOST = 30;

const flat = (text) => text.replace(/\s+/g, " ").trim();
const kept = (draft) => draft.rows.filter((row) => row.on && flat(row.text));

export function draftOf(doc, item) {
  const steps = (outlineOf(item)?.steps || []).map(({ from, text }) => ({ from, text, on: true }));
  const read = (rows) => JSON.stringify(rows.map((row) => [row.from, row.text]));
  if (doc.planning?.item !== item.id || read(doc.planning.before) !== read(steps)) {
    doc.planning = { item: item.id, before: steps.map((row) => ({ ...row })), rows: steps };
  }
  return doc.planning;
}

export function changedPlan(draft) {
  const now = kept(draft);
  return now.length !== draft.before.length || now.some((row, at) => row.from !== draft.before[at].from || flat(row.text) !== flat(draft.before[at].text));
}

export function editsOf(draft) {
  if (!draft || !changedPlan(draft)) return {};
  return { plan: draft.item, steps: kept(draft).map((row) => (row.from === null ? { text: flat(row.text) } : { from: row.from, text: flat(row.text) })) };
}

let heard = () => {};
export const onEdited = (work) => (heard = work);

export const emptied = (draft) => Boolean(draft) && !kept(draft).length;

export function acceptSaid(draft) {
  if (!draft || emptied(draft) || !changedPlan(draft)) return t("Accept plan");
  return many("Accept {} step", "Accept {} steps", kept(draft).length);
}

export function added(draft, after = draft.rows.length - 1) {
  if (draft.rows.length >= MOST) return null;
  const row = { from: null, text: "", on: true };
  draft.rows.splice(after + 1, 0, row);
  return row;
}

export function moved(draft, row, by) {
  const at = draft.rows.indexOf(row);
  const to = at + by;
  if (to < 0 || to >= draft.rows.length) return false;
  draft.rows.splice(at, 1);
  draft.rows.splice(to, 0, row);
  return true;
}

function toEnd(field) {
  const range = document.createRange();
  range.selectNodeContents(field);
  range.collapse(false);
  const selection = window.getSelection();
  selection.removeAllRanges();
  selection.addRange(range);
}

export function planEditor(item, doc) {
  const outline = outlineOf(item);
  if (!outline || item.fixed) return null;
  const draft = draftOf(doc, item);
  const list = h("ol.pe-steps");
  const views = new Map();
  const more = h("button.pe-add", { type: "button", onclick: () => grow() }, mark("plus"), t("Add a step"));
  const root = h("div.pv-body.pe", {}, lead(outline), list, more, rest(outline, item.id));

  function count() {
    draft.rows.forEach((row, at) => views.get(row)?.named(at));
    more.hidden = draft.rows.length >= MOST;
  }

  function told() {
    count();
    heard();
  }

  function focusAt(at) {
    const row = draft.rows[Math.max(0, Math.min(at, draft.rows.length - 1))];
    const view = views.get(row);
    if (!view) return more.focus();
    row.on ? view.field.focus() : view.box.focus();
  }

  function grow(after) {
    const row = added(draft, after);
    if (!row) return;
    const at = draft.rows.indexOf(row);
    list.insertBefore(viewOf(row).element, views.get(draft.rows[at + 1])?.element || null);
    told();
    focusAt(at);
  }

  function drop(row) {
    const at = draft.rows.indexOf(row);
    if (at < 0) return at;
    draft.rows.splice(at, 1);
    const { element } = views.get(row);
    views.delete(row);
    element.remove();
    return at;
  }

  function flip(row) {
    if (row.from === null) focusAt(drop(row) - 1);
    else {
      row.on = !row.on;
      views.get(row).paint();
    }
    told();
  }

  function shift(row, by) {
    const other = views.get(draft.rows[draft.rows.indexOf(row) + by]);
    if (!other || !moved(draft, row, by)) return;
    const { element } = views.get(row);
    list.insertBefore(other.element, by < 0 ? element.nextSibling : element);
    told();
  }

  function clear(row) {
    const at = draft.rows.indexOf(row);
    if (row.from === null) drop(row);
    else {
      row.text = draft.before.find((each) => each.from === row.from).text;
      row.on = false;
      views.get(row).paint();
    }
    told();
    focusAt(at - 1);
  }

  function keyed(event, row) {
    if (event.isComposing) return;
    const move = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (event.key === "Enter") grow(draft.rows.indexOf(row));
    else if (event.key === "Backspace" && !flat(row.text)) clear(row);
    else if (event.key === "Escape") views.get(row).box.focus();
    else if (move && event.altKey) shift(row, move);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function dragged(event, row, grip) {
    event.preventDefault();
    grip.focus();
    grip.setPointerCapture(event.pointerId);
    const { element } = views.get(row);
    element.classList.add("moving");
    const move = ({ clientY }) => {
      const at = draft.rows.indexOf(row);
      const middle = (by) => {
        const box = views.get(draft.rows[at + by])?.element.getBoundingClientRect();
        return box && box.top + box.height / 2;
      };
      if (clientY < middle(-1)) shift(row, -1);
      else if (clientY > middle(1)) shift(row, 1);
    };
    const stop = () => {
      element.classList.remove("moving");
      grip.removeEventListener("pointermove", move);
      grip.removeEventListener("lostpointercapture", stop);
    };
    grip.addEventListener("pointermove", move);
    grip.addEventListener("lostpointercapture", stop);
  }

  function viewOf(row) {
    const box = h("button.pe-box", { type: "button", onclick: () => flip(row) });
    const field = h("span.pe-text", { role: "textbox", spellcheck: "false", "data-hint": t("New step") });
    const grip = h("button.pe-grip", { type: "button", "aria-label": t("Move step"), "data-tip": t("Move step"), "data-side": "top" }, mark("grip"));
    const under = row.from === null ? "" : outline.steps.find((step) => step.from === row.from)?.detail;
    const [caret, body] = detail(`${item.id}:step:${row.from}`, under);
    const element = h("li", {}, box, field, caret, grip, body);
    const shown = () => (field.innerHTML = led(row.text));
    const paint = () => {
      element.classList.toggle("off", !row.on);
      box.replaceChildren(mark(row.on ? "done" : "box"));
      box.setAttribute("aria-label", row.on ? t("Leave out") : t("Bring back"));
      field.setAttribute("contenteditable", row.on ? "plaintext-only" : "false");
      shown();
    };
    field.addEventListener("focus", () => {
      if (field.textContent === row.text) return;
      field.textContent = row.text;
      toEnd(field);
    });
    field.addEventListener("input", () => {
      if (field.textContent.length > LONGEST) {
        field.textContent = field.textContent.slice(0, LONGEST);
        toEnd(field);
      }
      row.text = field.textContent;
      told();
    });
    field.addEventListener("blur", () => {
      if (!views.has(row)) return;
      if (flat(row.text)) return shown();
      if (row.from === null) drop(row);
      else {
        row.text = draft.before.find((each) => each.from === row.from).text;
        shown();
      }
      told();
    });
    field.addEventListener("keydown", (event) => keyed(event, row));
    grip.addEventListener("pointerdown", (event) => dragged(event, row, grip));
    grip.addEventListener("keydown", (event) => {
      const move = { ArrowUp: -1, ArrowDown: 1 }[event.key];
      if (!move) return;
      event.preventDefault();
      event.stopPropagation();
      shift(row, move);
    });
    const view = { element, box, field, paint, named: (at) => field.setAttribute("aria-label", t("Step {}", at + 1)) };
    views.set(row, view);
    paint();
    return view;
  }

  root.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    document.activeElement.blur();
  });
  draft.rows.forEach((row) => list.append(viewOf(row).element));
  count();
  return root;
}
