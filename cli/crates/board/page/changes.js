import { asBefore, bar, bulkOf, bySize, figuresOf, slid } from "./bulk.js";
import { escape, h, replace } from "./dom.js";
import { copyButton } from "./diffblock.js";
import { glyph } from "./glyphs.js";
import { highlight, languageOf } from "./md.js";
import { expander } from "./expand.js";
import { gapsOf, parse } from "./patch.js";
import { keepFocus } from "./reviewstep.js";
import { nameOf } from "./reviewsteps.js";
import { restore, sash } from "./sash.js";
import { t } from "./words.js";

const LARGE = 3000;
const CODE = new Set(["ts", "js", "rs", "py", "go", "java", "kt", "rb", "sh", "cs", "c", "h", "cpp", "swift", "php", "scala"]);
const KINDS = {
  added: '<path d="M8 5.6v4.8M5.6 8h4.8"/>',
  modified: '<circle cx="8" cy="8" r="1.4" fill="currentColor" stroke="none"/>',
  deleted: '<path d="M5.6 8h4.8"/>',
  conflict: '<path d="M8 5v3.6M8 11v.1"/>',
  renamed: '<path d="M5.4 8h5M8.6 5.8 10.8 8l-2.2 2.2"/>',
};
const SIZES = { piece: { name: "piece-w", min: 280, max: 720 }, list: { name: "changes-w", min: 240, max: 520 }, open: { name: "changes-open-w", min: 400, max: 800 } };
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
  const status = file.conflict ? `${statusOf(file)} · ${t("Conflict")}` : statusOf(file);
  return file.from ? `${file.from} → ${file.path} · ${status}` : `${file.path} · ${status}`;
}

export function stateOf(file) {
  if (file.binary) return t("Binary file");
  if (file.added + file.removed > LARGE) return t("Too large to show here");
  if (!file.hunks.length && file.conflict) return t("Conflict");
  if (!file.hunks.length) return t("No changes to the content");
  return "";
}

function painter(path) {
  const language = languageOf(path);
  if (!CODE.has(language)) return (text) => escape(text) || " ";
  const depth = { value: 0 };
  return (text) => highlight(text, language, depth) || " ";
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
    if (!load) return null;
    if (found.to === null) return file.status === "added" || file.status === "deleted" ? null : expander({ gap: found, load: fetched, line });
    return found.to - found.from + 1 > 0 ? expander({ gap: found, top: at === 0, load: fetched, line }) : null;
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

export function createChanges({ refresh = null, review = null, sized = false, lines = null } = {}) {
  const prefix = `cfile-${++made}`;
  const still = window.matchMedia("(prefers-reduced-motion: reduce)");
  const list = h("ul.cfiles");
  const body = h("div.changes-body");
  const reviewing = review ? h("button.btn.ghost.changes-review", { type: "button", hidden: true, onclick: () => review() }, t("Review|view"), h("kbd", {}, "R")) : null;
  const head = h("div.changes-head", {}, h("h2.changes-label", {}, t("Changes")), reviewing);
  const lead = h("div.changes-lead");
  const foot = h("div.changes-foot");
  const element = h(`section.changes${sized ? ".sized" : ""}`, { "aria-label": t("Panel") }, lead, head, body, foot);
  let files = [];
  let rows = [];
  let folds = [];
  let open = "";
  let shown;
  let most = 1;
  let ordered = true;
  let large = false;

  const idOf = (file) => `${prefix}-${file.path.replace(/[^\w-]/g, (each) => `_${each.charCodeAt(0)}`)}`;
  const size = () => (large ? SIZES.piece : open ? SIZES.open : SIZES.list);
  const border = sized
    ? sash({
        name: () => size().name,
        label: t("Resize the changes"),
        invert: true,
        measure: () => element.getBoundingClientRect().width,
        bounds: () => ({ min: size().min, max: element.parentElement ? Math.min(size().max, element.parentElement.getBoundingClientRect().width - 360) : size().max }),
      })
    : null;
  if (sized) for (const each of Object.values(SIZES)) restore(each.name);

  function fold(file, moved) {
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
    const holder = h(`div.cfold${moved && !still.matches ? ".opening" : ""}`, { id: idOf(file) }, h("div.cfold-in", {}, card));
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
        folds[index] = fold(files[index], moved);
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
    if (!path) left();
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

  function rowOf(file) {
    const shown = nameOf(file, files);
    const status = file.conflict ? "conflict" : file.status;
    const told = [said(file), figuresOf(file)].filter(Boolean).join(" · ");
    return h(
      "li",
      {},
      h(
        `button.cfile.${status}`,
        { type: "button", "aria-label": told, "data-tip": told, "data-side": "top", "aria-expanded": "false", "aria-controls": idOf(file), "data-focus": `cfile:${file.path}`, onclick: () => pick(open === file.path ? "" : file.path) },
        h("span.cfile-name", {}, h("span.name", {}, shown), status === "modified" ? null : kindOf(status)),
        bar(file, most),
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

  function update({ diff, error = "", reviewable = false, foot: below = [], lead: above = null, bare = false, live = false, wide = false }) {
    large = wide;
    element.classList.toggle("wide", wide);
    if (reviewing) reviewing.hidden = !reviewable;
    head.hidden = bare;
    body.hidden = bare;
    if (above !== lead.firstChild) replace(lead, above);
    if (below.some((each, at) => each !== foot.children[at]) || below.length !== foot.children.length) replace(foot, below);
    const key = error ? `error:${error}` : diff ?? null;
    if (key === shown) return ordered || open || (live && read()) || resort();
    shown = key;
    if (error) return note(t("Couldn't load the changes"), refresh ? h("button.link", { type: "button", onclick: () => refresh() }, t("Try again")) : null);
    if (diff === null || diff === undefined) return note(t("Loading…"));
    const before = files;
    files = placed(parse(diff), before, live);
    if (!files.length) return note(t("No changes yet"));
    if (!files.some((file) => file.path === open)) open = "";
    const kept = new Map(before.map((file, at) => [file.path, at]));
    const same = files.map((file) => (before[kept.get(file.path)]?.text === file.text && nameOf(before[kept.get(file.path)], before) === nameOf(file, files) ? kept.get(file.path) : -1));
    [rows, folds] = [files.map((file, at) => rows[same[at]] || rowOf(file)), files.map((_file, at) => folds[same[at]] || null)];
    settle();
    mark(false);
  }

  const read = () => list.matches(":hover") || list.contains(document.activeElement);

  function placed(found, before, live) {
    ordered = !before.length || !(open || (live && read()));
    return ordered ? bySize(found) : asBefore(found, before.map((file) => file.path));
  }

  function settle() {
    most = Math.max(1, ...files.map(bulkOf));
    files.forEach((file, at) => rows[at].firstElementChild.lastElementChild.replaceWith(bar(file, most)));
    keepFocus(element, () =>
      slid(rows, still.matches, () => {
        replace(list, rows);
        if (body.firstChild !== list) replace(body, list);
      }),
    );
  }

  function resort() {
    const wanted = bySize(files);
    ordered = true;
    if (wanted.every((file, at) => file === files[at])) return;
    const at = wanted.map((file) => files.indexOf(file));
    [files, rows, folds] = [wanted, at.map((each) => rows[each]), at.map((each) => folds[each])];
    settle();
  }

  const left = () => setTimeout(() => ordered || open || read() || !list.isConnected || resort(), 0);
  list.addEventListener("pointerleave", left);
  list.addEventListener("focusout", left);

  function show(path) {
    if (files.some((file) => file.path === path)) pick(path, true);
  }

  function destroy() {
    document.removeEventListener("keydown", keys);
  }

  return { element, sash: border, update, show, destroy };
}
