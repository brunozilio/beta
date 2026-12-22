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
const NAMING = ["pattern", "query", "url", "skill", "name", "path", "file_path", "workflow", "run", "title", "command", "prompt", "id", "operation"];

const looks = (item) => item.kind === "tool" && (item.name === READ || SEARCHES.has(item.name));

export function quiet(item, asking = "") {
  if (item.kind === "thought") return true;
  if (!looks(item) || item.status === "failed") return false;
  return item.status !== "running" || item.name !== asking;
}

export function runsOf(drawn, { live = false, asking = "", mused = false } = {}) {
  const runs = [];
  for (const each of drawn) {
    const calm = quiet(each.item, asking) && !each.stands;
    const last = runs.at(-1);
    if (calm && last?.calm) last.list.push(each);
    else runs.push({ calm, list: [each] });
  }
  return runs.map(({ calm, list }, at) => {
    const now = live && at === runs.length - 1;
    const joins = list.some(({ item }) => looks(item)) || (mused && at === runs.length - 1);
    const grouped = calm && joins && (list.length > 1 || (now && list.some(({ item }) => looks(item))));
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
  if (input.service) return [input.service, input.tool || input.path || input.skill].filter(Boolean).join(" ").slice(0, LONGEST);
  const first = NAMING.map((each) => input[each]).find((each) => typeof each === "string" && each);
  return (first || "").split("\n")[0].slice(0, LONGEST);
}

function nowOf(items, root) {
  const last = items.findLast((item) => item.status === "running") || items.findLast(looks);
  return last.kind === "thought" ? { lead: t("Thinking...") } : { lead: doing(last), code: targetOf(last, root) };
}

function pondered(items, took) {
  const spent = items.reduce((total, item) => total + (Number(item.took) || 0), 0);
  return { mark: "think", tone: "quiet", lead: t("Thought"), dim: spent ? took(spent) : "" };
}

function facing(run, items, live, ctx, took) {
  if (!items.some(looks)) return pondered(items, took);
  const said = counted(items, ctx.root);
  const open = opened(run, ctx.expanded);
  const quietly = { mark: mark("eye"), lead: live ? t("Exploring the code") : t("Explored the code"), dim: said };
  return live && !open ? { mark: working(), tone: "thinking", ...nowOf(items, ctx.root), count: items.length > 1 ? said : "" } : quietly;
}

export function explored({ list, live }, ctx, { entry, renewed, joined, keep, took }) {
  const items = list.map((each) => each.item);
  const nodes = list.map((each) => each.node);
  const run = { id: `run-${items[0].id}`, status: "done" };
  const inside = () => joined(nodes);
  const dressed = (node) => {
    node.classList.add("tl-run");
    node.classList.toggle("live", live);
    node.dataset.item = `${items[0].id}:0`;
    node.dataset.run = `${run.id}:show`;
    node.dataset.holds = items.map((item) => item.id).join(" ");
    return node;
  };
  const build = (view) => dressed(entry(view, run, facing(run, items, live, view, took), inside));
  const renew = (node, view) => {
    const done = renewed(node, view, run, facing(run, items, live, view, took), inside);
    if (done) dressed(node);
    return done;
  };
  return keep(ctx, run.id, [live, ctx.root, ...items, ...nodes], build, renew);
}

export const stepsIn = (node) => node.dataset.holds?.split(" ").length || 1;

export const isLive = (node) => Boolean(["tl-run", "tl-filed"].some((name) => node?.classList.contains(name)) && node.classList.contains("live"));

export function nodesByItem(inner) {
  const found = new Map();
  for (const node of inner.querySelectorAll("[data-holds]")) for (const id of node.dataset.holds.split(" ")) found.set(id, node);
  for (const node of inner.querySelectorAll("[data-item]")) if (!node.dataset.holds) found.set(node.dataset.item.replace(/:0$/, ""), node);
  return found;
}
