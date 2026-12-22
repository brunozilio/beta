import { h, icon } from "./dom.js";
import { delta } from "./diffblock.js";
import { whenOf } from "./figures.js";
import { webLink } from "./prrows.js";
import { deploysOf, liveState, stagesOf, toneOf } from "./stages.js";
import { sinceOf } from "./stays.js";
import { lasted } from "./summary.js";
import { money, t } from "./words.js";

const TITLE = 120;
const LINE = 240;
const WORDS = 4;
export const SEALING = 320;
const LATER = new Set(["pull", "note"]);
const REFUSED = new Set(["CHANGES_REQUESTED", "DISMISSED"]);

function pullsOf(card) {
  const trees = (Array.isArray(card.trees) ? card.trees : []).filter((tree) => tree?.pull).map((tree) => ({ ...tree.pull, repo: tree.name || "" }));
  return trees.length ? trees : [card.pull].filter(Boolean);
}

function unmerged(card) {
  const pulls = pullsOf(card);
  if (pulls.length) return pulls.some((pull) => pull.state !== "MERGED");
  return card.planState !== "accepted" || Number(card.added) + Number(card.removed) > 0;
}

function finishedAt(card) {
  const merges = card.items.filter((item) => item.kind === "pull" && item.event === "merged").map((item) => Number(item.at) || 0);
  return Math.max(0, sinceOf(card) || 0, ...merges);
}

function resultOf(items) {
  const opened = items.findIndex((item) => item.kind === "pull" && item.event === "opened");
  const last = (some) => some.findLast((item) => item.kind === "result" && String(item.text || "").trim());
  return (opened > 0 && last(items.slice(0, opened))) || last(items) || null;
}

export function receiptOf(card) {
  if (card?.column !== "done" || liveState(card) !== "todo" || card.items.some((item) => item.status === "pending")) return null;
  const at = finishedAt(card);
  if (!at || unmerged(card) || toneOf(card, stagesOf(card).at(-1)) === "fail") return null;
  const first = card.items.findIndex((item) => Number(item.at) > at);
  const before = first < 0 ? card.items : card.items.slice(0, first);
  const later = card.items.slice(before.length);
  const result = resultOf(before);
  if (!result || later.some((item) => !LATER.has(item.kind))) return null;
  if (!pullsOf(card).length && before.findLast((item) => !LATER.has(item.kind) && item.kind !== "console") !== result) return null;
  return { key: `receipt:${at}`, at, result: result.text, notes: later.filter((item) => item.kind === "note").map((item) => item.id) };
}

const HEADING = /^\s*(#{1,6}\s|\*\*[^*]+\*\*:?\s*$)/;
const LISTED = /^\s*([-*+>]\s|\d+[.)]\s|\||-{3,})/;

function firstProse(text) {
  const blocks = String(text).replace(/```[\s\S]*?(```|$)/g, "").split(/\n\s*\n/);
  for (const block of blocks) {
    const lines = block.split("\n").filter((line) => line.trim() && !HEADING.test(line));
    const end = lines.findIndex((line) => LISTED.test(line));
    const prose = (end < 0 ? lines : lines.slice(0, end)).join(" ").trim();
    if (prose || end === 0) return prose;
  }
  return "";
}

const plain = (text) => text.replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/\*\*|__|[`*]/g, "").replace(/\s+/g, " ").trim();

function sentencesOf(text) {
  const parts = [...new Intl.Segmenter(undefined, { granularity: "sentence" }).segment(text)].map((each) => each.segment.trim());
  return parts.filter((part) => part && !part.endsWith(":"));
}

function clipped(sentences) {
  let line = "";
  for (const each of sentences) {
    if (line && line.length + each.length >= LINE) break;
    line = line ? `${line} ${each}` : each;
  }
  return line.length > LINE ? `${line.slice(0, LINE).replace(/\s+\S*$/, "")}…` : line;
}

export function wordsOf(card, result) {
  const sentences = sentencesOf(plain(firstProse(result)));
  const from = sentences.findIndex((each) => each.split(" ").length >= WORDS);
  if (from < 0) return { title: card.title, line: "" };
  const told = sentences.slice(from);
  if (told[0].length > TITLE) return { title: card.title, line: clipped(told) };
  return { title: told[0].replace(/\.$/, ""), line: clipped(told.slice(1)) };
}

function approversOf(card) {
  const names = new Set();
  const judge = (name, state) => {
    if (name && state === "APPROVED") names.add(name);
    if (REFUSED.has(state)) names.delete(name);
  };
  for (const item of card.items) if (item.kind === "pull") judge(item.by?.name, item.event === "approved" ? "APPROVED" : item.state);
  for (const pull of pullsOf(card)) for (const review of Array.isArray(pull.reviews) ? pull.reviews : []) judge(review.by, review.state);
  return [...names];
}

function linked(url, text) {
  const href = webLink(url);
  return href ? h("a", { href, target: "_blank", rel: "noopener noreferrer" }, text) : h("span", {}, text);
}

function pullLine(pull, several, card) {
  const added = Number(pull.additions) || (several ? 0 : Number(card.added)) || 0;
  const removed = Number(pull.deletions) || (several ? 0 : Number(card.removed)) || 0;
  return h("span.rc-part", {}, linked(pull.url, `${several && pull.repo ? `${pull.repo} ` : ""}#${pull.number}`), added || removed ? delta(added, removed) : null);
}

function whereOf(card, at) {
  const deploys = deploysOf(card).filter((each) => each.event === "deployed" && each.environment);
  if (!deploys.length) return [pullsOf(card).length ? t("Merged") : t("Done|column"), [h("span.rc-part", {}, whenOf(at))]];
  return [t("Deployed"), deploys.map((each) => h("span.rc-part", {}, linked(each.url, each.environment), each.at ? h("span", {}, whenOf(each.at)) : null))];
}

export function rowsOf(card, at) {
  const pulls = pullsOf(card);
  const approvers = approversOf(card);
  const spent = card.spent || {};
  return [
    whereOf(card, at),
    pulls.length ? [t("Pull request"), pulls.map((pull) => pullLine(pull, pulls.length > 1, card))] : null,
    approvers.length ? [t("Approved by"), approvers.join(", ")] : null,
    Number(spent.worked) > 0 ? [t("Agent time"), lasted(spent.worked)] : null,
    Number(spent.cost) > 0 ? [t("Cost"), money(spent.cost)] : null,
  ].filter(Boolean);
}

function sealOf(elapsed) {
  const fresh = elapsed < SEALING;
  return h(`span.rc-seal${fresh ? ".fresh" : ""}`, { "aria-hidden": "true", style: fresh ? { animationDelay: `${-elapsed}ms` } : null }, icon("check"));
}

export function receipt(card, found, { open, elapsed = SEALING, toggle }) {
  const { title, line } = wordsOf(card, found.result);
  return h(
    "section.rc",
    { "aria-labelledby": "rc-title", "data-item": "receipt" },
    sealOf(elapsed),
    h("h2", { id: "rc-title" }, title),
    line ? h("p", {}, line) : null,
    h("dl", {}, rowsOf(card, found.at).map(([name, value]) => h("div", {}, h("dt", {}, name), h("dd", {}, value)))),
    h("button.link", { type: "button", "aria-expanded": String(open), "data-focus": "receipt", onclick: () => toggle(found.key) }, open ? t("Hide how it was made") : t("See how it was made")),
  );
}

export function covered(nodes, found, open) {
  if (open) return nodes;
  const notes = new Set(found.notes.map((id) => `${id}:0`));
  const left = nodes.filter((node) => notes.has(node.dataset.item));
  left[0]?.classList.remove("joined");
  left.at(-1)?.classList.remove("links");
  return left;
}
