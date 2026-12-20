import { h, icon } from "./dom.js";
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
    else if (j < added.length && (i === removed.length || table[i][j + 1] >= table[i + 1][j])) out.push(["add", added[j++]]);
    else out.push(["del", removed[i++]]);
  }
  return out;
}

function rowsOf(removed, added, place) {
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

export function diffBlock({ removed = [], added = [], place, language, open, onToggle, onOpen, openLabel = t("Open diff") }) {
  const rows = rowsOf(removed, added, place);
  const shown = open ? rows : rows.slice(0, SHOWN);
  const hidden = rows.length - shown.length;
  const depth = { value: 0 };
  return h(
    "div.diff-block",
    {},
    h(
      "div.rows",
      {},
      shown.map((row) =>
        h(
          `div.row.${row.kind}`,
          {},
          h("span.n", {}, String(row.n)),
          h("span.sign", {}, row.kind === "add" ? "+" : row.kind === "del" ? "-" : " "),
          h("span.code", { html: marked(row.line, row.other, language, depth) }),
        ),
      ),
    ),
    hidden > 0 || rows.length > SHOWN || onOpen
      ? h(
          "div.foot",
          {},
          hidden > 0 ? h("button", { onclick: onToggle }, many("{} more line", "{} more lines", hidden), icon("down")) : rows.length > SHOWN ? h("button", { onclick: onToggle }, t("Show less"), icon("up")) : h("span"),
          onOpen ? h("button.under", { onclick: onOpen }, openLabel) : null,
        )
      : null,
  );
}
