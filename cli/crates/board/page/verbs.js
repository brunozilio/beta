import { t } from "./words.js";

const DONE = {
  Read: () => t("Read|done"),
  Edit: () => t("Edited"),
  Write: () => t("Wrote"),
  Grep: () => t("Searched"),
  Glob: () => t("Searched"),
  Bash: () => t("Ran"),
  REPL: () => t("Ran"),
  Skill: () => t("Skill|tool"),
  WebFetch: () => t("Fetched"),
  WebSearch: () => t("Searched"),
  RepoMap: () => t("Mapped"),
  ServiceMap: () => t("Mapped"),
  NotebookEdit: () => t("Edited"),
};
const DOING = {
  Read: () => t("Read|tool"),
  Edit: () => t("Edit|tool"),
  Write: () => t("Write|tool"),
  Grep: () => t("Search|tool"),
  Glob: () => t("Find|tool"),
  Bash: () => t("Run|tool"),
  REPL: () => t("Run|tool"),
  Skill: () => t("Skill|tool"),
  WebFetch: () => t("Fetch|tool"),
  WebSearch: () => t("Search|tool"),
  RepoMap: () => t("Map|tool"),
  ServiceMap: () => t("Map|tool"),
  NotebookEdit: () => t("Edit|tool"),
};
const RUNS = new Set(["Bash", "REPL"]);

export const GLYPHS = {
  Read: "doc",
  Edit: "pencil",
  MultiEdit: "pencil",
  NotebookEdit: "pencil",
  Write: "added",
  Bash: "terminal",
  REPL: "terminal",
  Grep: "search",
  Glob: "search",
  WebSearch: "search",
  RepoMap: "search",
  ServiceMap: "search",
  WebFetch: "out",
  Skill: "spark",
};

export const doing = (item) => DOING[item.name]?.() ?? item.name;

export function verbOf(item) {
  const undone = item.status === "running" || (item.status === "failed" && !RUNS.has(item.name));
  return undone ? doing(item) : (DONE[item.name]?.() ?? doing(item));
}
