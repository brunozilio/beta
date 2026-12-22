import { h, split } from "./dom.js";
import { changeKept, pathOf } from "./edits.js";
import { t } from "./words.js";

const INDEX = "MEMORY.md";
const REMOVED = /^\s*rm\s+(?:-\w+\s+)*(["']?)([^\s"';&|$*]*\.agents\/memory\/[^\s"';&|$*]+)\1\s*$/;

export const coded = (text) => String(text).split(/`([^`]+)`/).map((part, at) => (at % 2 ? h("code", {}, part) : part));

const titled = (line) => line.match(/\[([^\]]+)\]\(/)?.[1] || "";

const slug = (path) => split(path).base.replace(/\.md$/, "");

export function removedBy(item, command) {
  return item.status === "done" ? slug(command.match(REMOVED)?.[2] || "") : "";
}

export function savedBy(item) {
  const { rows, added, removed } = changeKept(item);
  if (split(pathOf(item)).base === INDEX) {
    const changed = rows.find((each) => each.kind !== "ctx" && titled(each.line));
    return { lead: removed && !added ? t("Removed from memory") : t("Updated in memory"), text: (changed && titled(changed.line)) || INDEX };
  }
  const written = String((item.name === "Edit" ? item.input.new_string : item.input.content) ?? "");
  const about = written.match(/^description:\s*(["']?)(.+?)\1\s*$/m)?.[2];
  return { lead: item.name === "Edit" ? t("Updated in memory") : t("Saved to memory"), text: about || slug(pathOf(item)) };
}

export function memoryNote({ facts = [] }) {
  return h("span.tl-note", {}, facts.length > 1 ? facts.map((fact) => h("span.tl-fact", {}, coded(fact))) : coded(facts[0] || ""));
}
