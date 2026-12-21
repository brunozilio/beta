import { t } from "./words.js";

const LONG = 8;

export function tallyOf(items, index) {
  const before = items[index - 1];
  return items[index]?.kind === "result" && before?.kind === "console" && / · /.test(before.text) ? before.text.trim() : "";
}

export function repeated(items, index) {
  const next = items.slice(index + 1).find((each) => each.kind !== "console");
  return next?.kind === "result" && next.text.trim() === items[index].text.trim();
}

export function flipKey(item) {
  return item.status === "failed" ? `${item.id}:hide` : `${item.id}:show`;
}

export function opened(item, expanded) {
  return expanded.has(flipKey(item)) !== (item.status === "failed");
}

export function lastLine(text) {
  const lines = String(text ?? "").split("\n").map((line) => line.trim()).filter(Boolean);
  return lines[lines.length - 1] || "";
}

export function outcome(item) {
  if (item.status === "running") return { text: t("Running…"), tone: "" };
  if (item.status === "failed") return { text: lastLine(item.output) || t("Failed|state"), tone: "bad" };
  return { text: lastLine(item.output), tone: "" };
}

export function cut(lines, open) {
  if (open || lines.length <= LONG) return { head: lines, hidden: 0, tail: [] };
  return { head: lines.slice(0, 2), hidden: lines.length - 6, tail: lines.slice(-4) };
}
