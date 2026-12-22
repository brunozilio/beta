import { h, relative, split } from "./dom.js";
import { copyButton, delta, diffBlock, moreBar, rowsOf } from "./diffblock.js";
import { toldOf } from "./folding.js";
import { glyph, working } from "./glyphs.js";
import { languageOf } from "./md.js";
import { many, t } from "./words.js";

export const RECENT = 10;
export const WIDEST = 400;
export const TALLEST = 400;
const EDITS = new Set(["Edit", "Write", "NotebookEdit"]);
const LEAD = 40;
const counted = new WeakMap();

export const pathOf = (item) => String(item.input?.file_path ?? item.input?.notebook_path ?? "");

const isPlan = (item) => pathOf(item).includes(".agents/plans/");

export const planFile = (item) => isPlan(item) && item.status !== "failed";

export const memoryFile = (item) => /(^|\/)\.agents\/memory\/[^/]/.test(pathOf(item)) && item.status !== "failed";

const special = (item) => planFile(item) || memoryFile(item);

export const isPlain = (item) => isEdit(item) && !special(item);

export const isEdit = (item) => item.kind === "tool" && EDITS.has(item.name);

function linesOf(item) {
  const input = item.input || {};
  const lines = (text) => (text === undefined || text === null || text === "" ? [] : String(text).split("\n"));
  if (item.name === "Edit") return { removed: lines(input.old_string), added: lines(input.new_string) };
  if (item.name === "NotebookEdit") return { removed: [], added: input.edit_mode === "delete" ? [] : lines(input.new_source) };
  return { removed: [], added: lines(String(input.content ?? "").replace(/\n$/, "")) };
}

function clipped(line, other) {
  if (line.length <= WIDEST) return line;
  let from = 0;
  while (other !== undefined && from < line.length && line[from] === other[from]) from += 1;
  from = from > WIDEST / 2 ? from - LEAD : 0;
  return `${from ? "…" : ""}${line.slice(from, from + WIDEST)}${from + WIDEST < line.length ? "…" : ""}`;
}

export function changeOf(item) {
  const { removed, added } = linesOf(item);
  if ([...removed, ...added].some((line) => line.includes("\0"))) return { rows: [], added: 0, removed: 0 };
  const all = rowsOf(removed, added);
  const changed = (row) => row.kind !== "ctx";
  const rows = all.slice(Math.max(0, all.findIndex(changed)), all.findLastIndex(changed) + 1);
  return {
    rows: rows.map((row) => ({ ...row, line: clipped(row.line, row.other), other: row.other === undefined ? undefined : clipped(row.other, row.line) })),
    added: all.filter((row) => row.kind === "add").length,
    removed: all.filter((row) => row.kind === "del").length,
  };
}

export function changeKept(item) {
  if (!counted.has(item)) counted.set(item, changeOf(item));
  return counted.get(item);
}

export function openByItself(items, near = new Set()) {
  const edits = items.filter((item) => isPlain(item)).map((item) => item.id);
  return new Set([...edits.slice(-RECENT), ...edits.filter((id) => near.has(id))]);
}

export function isOpen(id, expanded, own) {
  if (expanded.has(`${id}:shut`)) return false;
  return expanded.has(`${id}:open`) || expanded.has(id) || own.has(id);
}

export function flip(id, open, ctx) {
  ctx.expanded.delete(`${id}:${open ? "open" : "shut"}`);
  ctx.toggle(`${id}:${open ? "shut" : "open"}`);
}

function linesView(item, rows, shown, ctx) {
  const open = ctx.expanded.has(item.id);
  const past = open ? rows.length - TALLEST : 0;
  return [
    diffBlock({ rows: past > 0 ? rows.slice(0, TALLEST) : rows, language: languageOf(shown), open, onToggle: () => ctx.toggle(item.id), focus: `more:${item.id}` }),
    past > 0 && ctx.reviewFile ? moreBar(many("{} more line", "{} more lines", past), () => ctx.reviewFile(shown), false, `rest:${item.id}`) : null,
  ];
}

export function fileCard({ path, items }, ctx) {
  const { dir } = split(path);
  const out = ctx.reviewFile ? h("button.icon-btn", { type: "button", "aria-label": t("Open in review"), "data-tip": t("Open in review"), "data-side": "top", "data-focus": `out:${items[0].id}`, onclick: () => ctx.reviewFile(path) }, glyph("out")) : null;
  const parts = items.map((item) => [item, changeKept(item).rows]).filter(([, rows]) => rows.length);
  return h(
    "section.codecard.inset.ed-card",
    { "aria-label": path },
    dir || out ? h("header.ed-head", {}, h("span.ed-dir", {}, dir), out) : null,
    parts.map(([item, rows]) => h("div.ed-part", {}, linesView(item, rows, path, ctx))),
  );
}

function markOf(item) {
  if (item.status === "running") return working();
  return glyph(item.status === "failed" ? "fail" : "doc");
}

export function editCard(item, ctx, { verb, onFold, opening }) {
  const shown = relative(pathOf(item), ctx.root);
  const { base, dir } = split(shown);
  const change = changeKept(item);
  const failed = item.status === "failed";
  const place = !failed && ctx.reviewFile;
  const head = h(
    "header.ed-head",
    {},
    h(
      "button.ed-fold",
      { type: "button", "aria-label": `${verb} ${shown}`, "aria-expanded": "true", "data-focus": `edit:${item.id}`, onclick: onFold },
      h("span.ed-mark", {}, markOf(item)),
      h("span.ed-name", {}, base),
      dir ? h("span.ed-dir", {}, dir) : null,
      failed ? h("span.tl-side.bad", {}, t("Failed|state")) : change.rows.length ? delta(change.added, change.removed) : null,
    ),
    failed && item.told ? copyButton(item.output) : null,
    place ? h("button.icon-btn", { type: "button", "aria-label": t("Open in review"), "data-tip": t("Open in review"), "data-side": "top", "data-focus": `out:${item.id}`, onclick: () => ctx.reviewFile(shown) }, glyph("out")) : null,
  );
  const why = failed ? toldOf(item).trim() : "";
  const body = failed
    ? why && h("p.ed-why", {}, why)
    : change.rows.length
      ? linesView(item, change.rows, shown, ctx)
      : null;
  return h(`section.codecard.inset.ed-card${failed ? ".fail" : ""}`, { "aria-label": shown }, head, body ? h(`div.fold${opening ? ".opening" : ""}`, {}, h("div.fold-in", {}, body)) : null);
}
