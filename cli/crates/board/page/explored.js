import { relative, split } from "./dom.js";
import { pathOf } from "./edits.js";
import { opened } from "./folding.js";
import { working } from "./glyphs.js";
import { mark } from "./taskmarks.js";
import { doing } from "./verbs.js";
import { many, t } from "./words.js";

const READ = "Read";
const SEARCHES = new Set(["Grep", "Glob", "WebSearch", "RepoMap", "ServiceMap"]);
const LONGEST = 120;

const looks = (item) => item.kind === "tool" && (item.name === READ || SEARCHES.has(item.name));

export function quiet(item, asking = "") {
  if (item.kind === "thought") return true;
  if (!looks(item) || item.status === "failed") return false;
  return item.status !== "running" || item.name !== asking;
}

export function runsOf(drawn, { live = false, asking = "" } = {}) {
  const runs = [];
  for (const each of drawn) {
    const calm = quiet(each.item, asking) && !each.stands;
    const last = runs.at(-1);
    if (calm && last?.calm) last.list.push(each);
    else runs.push({ calm, list: [each] });
  }
  return runs.map(({ calm, list }, at) => {
    const now = live && at === runs.length - 1;
    const grouped = calm && list.some(({ item }) => looks(item)) && (list.length > 1 || now);
    return { list, grouped, live: grouped && now };
  });
}

export function counted(items, root) {
  const files = new Set(items.filter((item) => item.name === READ).map((item) => relative(pathOf(item), root)));
  const searches = items.filter((item) => SEARCHES.has(item.name)).length;
  return [files.size ? many("{} file", "{} files", files.size) : "", searches ? many("{} search", "{} searches", searches) : ""].filter(Boolean).join(" · ");
}

export function targetOf(item, root) {
  if (item.name === READ) return split(relative(pathOf(item), root)).base;
  const input = item.input || {};
  return String(input.pattern || input.query || input.url || input.skill || input.name || input.path || input.file_path || "").slice(0, LONGEST);
}

function nowOf(items, root) {
  const last = items.findLast((item) => item.status === "running") || items.findLast(looks);
  return last.kind === "thought" ? { lead: t("Thinking...") } : { lead: doing(last), code: targetOf(last, root) };
}

export function explored({ list, live }, ctx, { entry, joined }) {
  const items = list.map((each) => each.item);
  const said = counted(items, ctx.root);
  const run = { id: `run-${items[0].id}`, status: "done" };
  const open = opened(run, ctx.expanded);
  const quietly = { mark: mark("eye"), lead: live ? t("Exploring the code") : t("Explored the code"), dim: said };
  const look = live && !open ? { mark: working(), tone: "thinking", ...nowOf(items, ctx.root), count: items.length > 1 ? said : "" } : quietly;
  const node = entry(ctx, run, look, () => joined(list.map((each) => each.node)));
  node.classList.add("tl-run");
  node.classList.toggle("live", live);
  node.dataset.item = `${items[0].id}:0`;
  node.dataset.run = `${run.id}:show`;
  node.dataset.holds = items.map((item) => item.id).join(" ");
  return node;
}

export const stepsIn = (node) => node.dataset.holds?.split(" ").length || 1;

export const isLive = (node) => Boolean(node?.classList.contains("tl-run") && node.classList.contains("live"));

export function nodesByItem(inner) {
  const found = new Map();
  for (const node of inner.querySelectorAll("[data-holds]")) for (const id of node.dataset.holds.split(" ")) found.set(id, node);
  for (const node of inner.querySelectorAll("[data-item]")) if (!node.dataset.holds) found.set(node.dataset.item.replace(/:0$/, ""), node);
  return found;
}
