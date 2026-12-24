import { printedExit } from "./background.js";
import { bared, failure } from "./exits.js";
import { t } from "./words.js";

const LONG = 8;
const SENTENCE = 2000;
const LEFT_OUT = /^\.\.\. \d+ \S+ \(\d+ [^)]+\) \S/;
const ALIGNED = /\S(?: {2,}|\t)\S|^\s*\d*\s*[|│]/;

export function tallyOf(items, index) {
  const before = items[index - 1];
  return items[index]?.kind === "result" && before?.kind === "console" && / · /.test(before.text) ? before.text.trim() : "";
}

export const interrupted = (item) => item?.kind === "console" && item.about === "interrupted";

export function endOf(items, index) {
  let at = index + 1;
  while (items[at]?.kind === "console") at += 1;
  return items[at]?.kind === "result" ? at : -1;
}

export function cutShort(items, index) {
  let at = index - 1;
  while (items[at]?.kind === "console" && !interrupted(items[at])) at -= 1;
  return interrupted(items[at]);
}

export function repeated(items, index) {
  const end = endOf(items, index);
  return end >= 0 && !cutShort(items, end) && items[end].text.trim() === items[index].text.trim();
}

export function saidBefore(items, index) {
  const text = String(items[index].text ?? "").trim();
  const before = items.slice(0, index);
  const turn = before.slice(before.findLastIndex((item) => item.kind === "user") + 1);
  return !text || turn.some((item) => item.kind === "text" && item.text.trim() === text);
}

export function flipKey(item) {
  return item.status === "failed" ? `${item.id}:hide` : `${item.id}:show`;
}

export function opened(item, expanded) {
  return expanded.has(flipKey(item)) !== (item.status === "failed");
}

export function lastLine(text) {
  const lines = String(text ?? "").split("\n").map((line) => line.trim());
  return lines.findLast((line) => /[\p{L}\p{N}]/u.test(line) && !/^\.\.\. \d/.test(line)) || "";
}

export const toldOf = (item) => bared(item, String(item.told || (item.output ?? "")));

export function linesOf(item) {
  const text = toldOf(item).replace(/\n+$/, "");
  const lines = text ? text.split("\n") : [];
  if (item.status !== "failed") return lines.map((text) => ({ text, wraps: false }));
  const aligned = lines.filter((line) => ALIGNED.test(line)).length > 1;
  return lines.map((text) => ({ text, wraps: text.length <= SENTENCE && !(aligned && ALIGNED.test(text)) }));
}

export function outcome(item) {
  if (item.status === "running") return { text: t("Running…"), tone: "" };
  if (item.status === "failed") return failure(item);
  if (item.missing) return { text: t("{} not found", item.missing), tone: "bad" };
  const last = item.name === "Bash" && !item.quiet ? lastLine(toldOf(item)) : "";
  return { text: printedExit(last) ? last : "", tone: "bad" };
}

export const leftOut = (line) => LEFT_OUT.test(line);

export function cut(lines, open) {
  if (open || lines.length <= LONG) return { head: lines, hidden: 0, tail: [] };
  return { head: lines.slice(0, 2), hidden: lines.length - 6, tail: lines.slice(-4) };
}
