import { h, icon, replace } from "./dom.js";
import { api, attempt } from "./app.js";
import { changedRows } from "./draft.js";
import { many, t } from "./words.js";

const GONE = 320;

function settle(element, out, done) {
  if (!out) {
    void element.offsetHeight;
    element.classList.remove("out");
    return;
  }
  element.classList.add("out");
  let finished = false;
  const end = () => {
    if (finished) return;
    finished = true;
    done();
  };
  element.addEventListener("transitionend", (event) => event.target === element && end());
  setTimeout(end, GONE);
}

export function createQueue({ glyph, onNow, onEdit, onRemove }) {
  const count = h("span.queue-count");
  const list = h("ul.queue-list");
  const element = h("section.dock-queue.out", { "aria-label": t("Queued messages"), hidden: true }, h("div.queue-in", {}, h("h3.dock-queue-head", {}, t("Queued"), h("i.queue-sep"), count), list));
  const rows = new Map();
  let shown = false;

  function row(entry) {
    const label = entry.text || t("Images");
    const files = entry.images?.length || 0;
    const button = (tip, aria, name, run, keys) => h("button.icon-btn", { type: "button", "data-tip": tip, "data-keys": keys, "data-side": "top", "aria-label": aria, onclick: () => run(entry) }, name);
    const keys = h("span.queue-keys", {}, h("kbd", {}, "⌘"), h("kbd", {}, "↵"));
    const now = button(t("Send now"), t("Send now: {}", label), icon("arrowUp"), onNow);
    const edit = button(t("Edit"), t("Edit queued message: {}", label), glyph("pencil", 16), onEdit);
    const remove = button(t("Remove"), t("Remove queued message: {}", label), icon("x"), onRemove);
    const attached = files ? h("span.queued-files", { "data-tip": many("{} image attached", "{} images attached", files) }, glyph("clip", 14), String(files)) : null;
    const wait = h("span.queued-wait", { hidden: true }, t("Sending…"));
    const inner = h("div.queued-in", {}, h("span.queued-text", {}, label), attached, wait, keys, now, edit, remove);
    return { element: h("li.queued.out", {}, inner), keys, now, edit, remove, wait };
  }

  function mark(entries) {
    entries.forEach((entry, index) => {
      const found = rows.get(entry.id);
      found.wait.hidden = !entry.slow;
      for (const each of [found.now, found.edit, found.remove]) each.hidden = Boolean(entry.sending);
      found.keys.hidden = index !== 0 || Boolean(entry.sending);
      found.now.dataset.keys = index === 0 ? "⌘ ↵" : "";
      found.edit.dataset.keys = index === entries.length - 1 ? "↑" : "";
    });
  }

  function show(entries) {
    const { leaving, entering } = changedRows([...rows.keys()], entries);
    for (const id of leaving) {
      const gone = rows.get(id).element;
      rows.delete(id);
      settle(gone, true, () => gone.remove());
    }
    entries.forEach((entry, index) => {
      if (!entering.includes(entry.id)) return;
      const made = row(entry);
      rows.set(entry.id, made);
      const after = entries.slice(index + 1).find((each) => rows.has(each.id) && !entering.includes(each.id));
      list.insertBefore(made.element, after ? rows.get(after.id).element : null);
    });
    mark(entries);
    replace(count, String(entries.length));
    const want = entries.length > 0;
    if (want && !shown) {
      element.hidden = false;
      settle(element, false);
    }
    if (!want && shown) settle(element, true, () => rows.size === 0 && (element.hidden = true));
    shown = want;
    for (const id of entering) settle(rows.get(id).element, false);
  }

  return { element, show };
}

export function sendQueued(id, item) {
  return attempt(() => api("POST", `/api/cards/${id}/queued`, { item }));
}

export async function takeQueued(id, item) {
  const taken = await attempt(() => api("DELETE", `/api/cards/${id}/queued`, { item }));
  return taken?.removed || null;
}
