import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { highlight } from "./md.js";
import { many, t } from "./words.js";

const SHOWN = 6;

function marked(line, other, language, depth) {
  if (other === undefined || line === other) return highlight(line, language, depth) || " ";
  let start = 0;
  while (start < line.length && start < other.length && line[start] === other[start]) start++;
  let end = 0;
  while (end < line.length - start && end < other.length - start && line[line.length - 1 - end] === other[other.length - 1 - end]) end++;
  const middle = line.slice(start, line.length - end);
  if (!middle.trim() || middle.length > line.length * 0.8) return highlight(line, language, depth) || " ";
  return `${highlight(line.slice(0, start), language, depth)}<span class="mark">${highlight(middle, language, depth)}</span>${highlight(line.slice(line.length - end), language, depth)}`;
}

function align(removed, added) {
  if (removed.length * added.length > 40000) return [...removed.map((line) => ["del", line]), ...added.map((line) => ["add", line])];
  const table = Array.from({ length: removed.length + 1 }, () => new Array(added.length + 1).fill(0));
  for (let i = removed.length - 1; i >= 0; i--)
    for (let j = added.length - 1; j >= 0; j--) table[i][j] = removed[i] === added[j] ? table[i + 1][j + 1] + 1 : Math.max(table[i + 1][j], table[i][j + 1]);
  const out = [];
  let i = 0;
  let j = 0;
  while (i < removed.length || j < added.length) {
    if (i < removed.length && j < added.length && removed[i] === added[j]) out.push(["ctx", removed[i++], j++]);
    else if (i < removed.length && (j === added.length || table[i + 1][j] >= table[i][j + 1])) out.push(["del", removed[i++]]);
    else out.push(["add", added[j++]]);
  }
  return out;
}

export function rowsOf(removed, added, place) {
  const start = place?.start ?? 0;
  const before = place?.before ?? [];
  const rows = before.map((line, index) => ({ kind: "ctx", n: start - before.length + index, line }));
  let oldLine = start;
  let newLine = start;
  const pairs = align(removed, added);
  pairs.forEach(([kind, line], index) => {
    const row = { kind, line, n: "" };
    if (kind === "ctx") {
      row.n = start ? newLine : "";
      oldLine++;
      newLine++;
    } else if (kind === "del") {
      row.n = start ? oldLine++ : "";
      const next = pairs[index + 1];
      if (next?.[0] === "add") row.other = next[1];
    } else {
      row.n = start ? newLine++ : "";
      const previous = pairs[index - 1];
      if (previous?.[0] === "del") row.other = previous[1];
    }
    rows.push(row);
  });
  (place?.after ?? []).forEach((line, index) => rows.push({ kind: "ctx", n: newLine + index, line }));
  return rows;
}

function retip(button, text) {
  button.dataset.tip = text;
  button.setAttribute("aria-label", text);
  if (button.closest(".tip")) return;
  const hovered = button.matches(":hover");
  if (!hovered && document.activeElement !== button) return;
  const shown = document.querySelector(".tip .tip-in");
  if (shown?.firstChild) shown.firstChild.textContent = text;
  else if (hovered) button.dispatchEvent(new PointerEvent("pointerover", { bubbles: true }));
}

export function copyButton(text) {
  let timer = 0;
  const button = h(
    "button.icon-btn.copy",
    {
      type: "button",
      "data-tip": t("Copy"),
      "data-side": "top",
      "aria-label": t("Copy"),
      onclick: (event) => {
        event.stopPropagation();
        navigator.clipboard?.writeText(typeof text === "function" ? text() : text).catch(() => {});
        button.classList.add("done");
        retip(button, t("Copied"));
        clearTimeout(timer);
        timer = setTimeout(() => {
          button.classList.remove("done");
          retip(button, t("Copy"));
        }, 1600);
      },
    },
    h("span.swap-a", {}, glyph("copy")),
    h("span.swap-b", {}, glyph("check")),
  );
  return button;
}

export function codeCard({ label, copy, body, className = "" }) {
  return h(`div.codecard${className ? `.${className}` : ""}`, {}, h("header", {}, h("span.codecard-label", {}, label), h("span.codecard-tools", {}, copyButton(copy))), body);
}

export function delta(added, removed) {
  return h("span.delta", {}, h("span.d-add", {}, `+${added}`), removed ? h("span.d-del", {}, `−${removed}`) : null);
}

export function moreBar(label, onclick, up = false, focus = null) {
  return h("button.more", { type: "button", "aria-expanded": String(up), "data-focus": focus, onclick }, h("span.more-i", {}, glyph("unfold", 14)), h("span.more-n", {}, label));
}

export function diffBlock({ rows, language, open, onToggle, onOpen, openLabel, focus }) {
  const shown = open ? rows : rows.slice(0, SHOWN);
  const hidden = rows.length - shown.length;
  const depth = { value: 0 };
  return h(
    "div.snippet",
    {},
    shown.map((row) =>
      h(
        `div.snip.${row.kind}`,
        {},
        h("span.n", {}, String(row.n)),
        h("span.s", {}, row.kind === "add" ? "+" : row.kind === "del" ? "-" : " "),
        h("span.t", { html: marked(row.line, row.other, language, depth) }),
      ),
    ),
    hidden > 0 ? moreBar(many("{} more line", "{} more lines", hidden), onToggle, false, focus) : rows.length > SHOWN ? moreBar(t("Show less"), onToggle, true, focus) : null,
    onOpen ? h("div.snippet-foot", {}, h("button.link", { type: "button", onclick: onOpen }, openLabel)) : null,
  );
}
