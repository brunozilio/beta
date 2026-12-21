import { escape, h, icon, replace, split } from "./dom.js";
import { copyButton } from "./diffblock.js";
import { glyph } from "./glyphs.js";
import { highlight, languageOf } from "./md.js";
import { expander } from "./expand.js";
import { gapsOf, parse } from "./patch.js";
import { restore, sash } from "./sash.js";
import { many, t } from "./words.js";

const LARGE = 3000;
const CODE = new Set(["ts", "js", "rs", "py", "go", "java", "kt", "rb", "sh", "cs", "c", "h", "cpp", "swift", "php", "scala"]);
const KINDS = {
  added: '<path d="M8 5.6v4.8M5.6 8h4.8"/>',
  modified: '<circle cx="8" cy="8" r="1.4" fill="currentColor" stroke="none"/>',
  deleted: '<path d="M5.6 8h4.8"/>',
  renamed: '<path d="M5.4 8h5M8.6 5.8 10.8 8l-2.2 2.2"/>',
};
const SIZES = { shut: { name: "changes-w", min: 240, max: 520 }, open: { name: "changes-open-w", min: 400, max: 800 } };
let made = 0;

function kindOf(status) {
  const holder = h(`span.cfile-kind.${status}`);
  holder.innerHTML = `<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.2"/>${KINDS[status] || KINDS.modified}</svg>`;
  return holder;
}

function statusOf(file) {
  if (file.status === "added") return t("added");
  if (file.status === "deleted") return t("deleted");
  if (file.status === "renamed") return t("renamed");
  return t("modified");
}

export function said(file) {
  const status = statusOf(file);
  return file.from ? `${file.from} → ${file.path} · ${status}` : `${file.path} · ${status}`;
}

export function stateOf(file) {
  if (file.binary) return t("Binary file");
  if (file.added + file.removed > LARGE) return t("Too large to show here");
  if (!file.hunks.length) return t("No changes to the content");
  return "";
}

function painter(path) {
  const language = languageOf(path);
  if (!CODE.has(language)) return (text) => escape(text) || " ";
  const depth = { value: 0 };
  return (text) => highlight(text, language, depth) || " ";
}

function gap(count, context) {
  return h(
    "div.cgap",
    { role: "separator", "aria-label": many("{} unchanged line", "{} unchanged lines", count) },
    h("span.cgap-i", { "aria-hidden": "true" }, "⋯"),
    h("span.cgap-n", {}, many("{} unchanged line", "{} unchanged lines", count)),
    context ? h("span.cgap-c", {}, context) : null,
  );
}

function snip(kind, number, sign, html) {
  return h(`div.snip.${kind}`, {}, h("span.n", {}, String(number)), h("span.s", {}, sign), h("span.t", { html }));
}

export function fileBody(file, load = null) {
  const state = stateOf(file);
  if (state) return h("div.cstate", {}, state);
  const paint = painter(file.path);
  const gaps = gapsOf(file);
  const line = (number, text) => snip("keep", number, "", paint(text));
  const fetched = (from, count) => load(file.path, from, count);
  const between = (at) => {
    const found = { ...gaps[at], context: file.hunks[at]?.context ?? "" };
    const count = found.to === null ? 0 : found.to - found.from + 1;
    if (!load) return count > 0 ? gap(count, found.context) : null;
    if (found.to === null) return file.status === "added" || file.status === "deleted" ? null : expander({ gap: found, load: fetched, line });
    return count > 0 ? expander({ gap: found, top: at === 0, load: fetched, line }) : null;
  };
  return h(
    "div.snippet.cdiff",
    {},
    file.hunks.map((hunk, index) => [
      between(index),
      hunk.lines.map((each) => snip(each.kind === "ctx" ? "keep" : each.kind, each.kind === "del" ? each.old : each.new, each.kind === "add" ? "+" : each.kind === "del" ? "−" : "", paint(each.text))),
    ]),
    between(file.hunks.length),
  );
}

function typing(target) {
  return Boolean(target?.closest?.("input, textarea, select, [contenteditable]:not([contenteditable='false'])"));
}

export function createChanges({ refresh = null, sized = false, shut, onShut, lines = null } = {}) {
  const prefix = `cfile-${++made}`;
  const still = window.matchMedia("(prefers-reduced-motion: reduce)");
  const list = h("ul.cfiles");
  const body = h("div.changes-body");
  const head = h(
    "div.changes-head",
    {},
    h("h2.changes-label", {}, t("Changes")),
    refresh ? h("button.icon-btn.quiet", { type: "button", "data-tip": t("Refresh changes"), "aria-label": t("Refresh changes"), onclick: () => refresh() }, icon("refresh")) : null,
  );
  const element = h(`section.changes${sized ? ".sized" : ""}`, { "aria-label": t("Changes") }, head, body);
  let files = [];
  let rows = [];
  let folds = [];
  let open = "";
  let shown;

  const size = () => (open ? SIZES.open : SIZES.shut);
  const border = sized
    ? sash({
        name: () => size().name,
        label: t("Resize the changes"),
        invert: true,
        measure: () => element.getBoundingClientRect().width,
        bounds: () => ({ min: size().min, max: element.parentElement ? Math.min(size().max, element.parentElement.getBoundingClientRect().width - 360) : size().max }),
        shut,
        onShut,
      })
    : null;
  if (sized) for (const each of Object.values(SIZES)) restore(each.name);

  function fold(file, index, moved) {
    const card = h(
      "div.codecard.cviewer",
      {},
      h(
        "header",
        {},
        h("span.codecard-label", {}, h("span.code", {}, file.path)),
        h(
          "span.codecard-tools",
          {},
          copyButton(file.text),
          h("button.icon-btn", { type: "button", "data-tip": t("Close"), "data-keys": "Esc", "data-side": "top", "aria-label": t("Close"), onclick: () => pick("") }, glyph("cross")),
        ),
      ),
      fileBody(file, lines),
    );
    const holder = h(`div.cfold${moved && !still.matches ? ".opening" : ""}`, { id: `${prefix}-${index}` }, h("div.cfold-in", {}, card));
    holder.addEventListener("animationend", () => holder.classList.remove("opening"), { once: true });
    return holder;
  }

  function shutFold(holder) {
    if (still.matches) return holder.remove();
    holder.classList.remove("opening");
    holder.classList.add("closing");
    holder.addEventListener("animationend", () => holder.remove(), { once: true });
  }

  function mark(moved) {
    rows.forEach((row, index) => {
      const on = files[index].path === open;
      const button = row.firstElementChild;
      row.classList.toggle("on", on);
      button.classList.toggle("on", on);
      button.setAttribute("aria-expanded", String(on));
      const holder = folds[index];
      if (on && !holder) {
        for (const stale of [...row.children].slice(1)) stale.remove();
        folds[index] = fold(files[index], index, moved);
        row.append(folds[index]);
      } else if (!on && holder) {
        folds[index] = null;
        moved ? shutFold(holder) : holder.remove();
      }
    });
    element.classList.toggle("open", Boolean(open));
    if (open) document.addEventListener("keydown", keys);
    else document.removeEventListener("keydown", keys);
  }

  function pick(path, focus = false) {
    const before = open;
    open = path;
    mark(true);
    const at = files.findIndex((file) => file.path === (path || before));
    const row = rows[at];
    if (focus || (!path && row?.contains(document.activeElement))) row?.firstElementChild.focus();
    if (path && row) setTimeout(() => row.isConnected && row.scrollIntoView({ block: "nearest", behavior: still.matches ? "auto" : "smooth" }), 260);
  }

  function keys(event) {
    if (!element.isConnected) return document.removeEventListener("keydown", keys);
    if (!open || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return;
    const at = files.findIndex((file) => file.path === open);
    if (event.key === "Escape") {
      event.preventDefault();
      const row = rows[at];
      pick("");
      row?.firstElementChild.focus();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = (at + (event.key === "ArrowDown" ? 1 : -1) + files.length) % files.length;
      pick(files[next].path, list.contains(document.activeElement));
    }
  }

  function rowOf(file, index) {
    const { base, dir } = split(file.path);
    return h(
      "li",
      {},
      h(
        `button.cfile.${file.status}`,
        { type: "button", title: said(file), "aria-expanded": "false", "aria-controls": `${prefix}-${index}`, onclick: () => pick(open === file.path ? "" : file.path) },
        kindOf(file.status),
        h("span.cfile-name", {}, h("span.name", {}, base), dir ? h("span.cfile-folder", {}, dir) : null),
        h("span.d-add", {}, file.added ? `+${file.added}` : ""),
        h("span.d-del", {}, file.removed ? `−${file.removed}` : ""),
      ),
    );
  }

  function note(text, action) {
    open = "";
    files = [];
    rows = [];
    folds = [];
    mark(false);
    replace(body, h("div.changes-note", {}, text, action));
  }

  function update({ diff, error = "" }) {
    const key = error ? `error:${error}` : diff ?? null;
    if (key === shown) return;
    shown = key;
    if (error) return note(t("Couldn't load the changes"), refresh ? h("button.link", { type: "button", onclick: () => refresh() }, t("Try again")) : null);
    if (diff === null || diff === undefined) return note(t("Loading…"));
    files = parse(diff);
    if (!files.length) return note(t("No changes yet"));
    if (!files.some((file) => file.path === open)) open = "";
    rows = files.map(rowOf);
    folds = rows.map(() => null);
    const digits = Math.max(...files.map((file) => String(Math.max(file.added, file.removed)).length));
    list.style.setProperty("--digits", String(digits + 1));
    replace(list, rows);
    replace(body, list);
    mark(false);
  }

  function show(path) {
    if (files.some((file) => file.path === path)) pick(path, true);
  }

  function destroy() {
    document.removeEventListener("keydown", keys);
  }

  return { element, sash: border, update, show, destroy };
}
