import { STAGES } from "./cardview.js";
import { reachOf, stagesOf, toneOf as stageTone } from "./stages.js";
import { t } from "./words.js";

export const ACTIONS = {
  plan: { label: () => t("Start planning"), word: "/plan" },
  stop: { label: () => t("Stop agent"), word: "/stop" },
  pull: { label: () => t("Open pull request"), word: "/pr" },
};

export function facing(view, known) {
  if (view?.name !== "card") return null;
  const pane = view.panes?.[view.at || 0];
  if (!pane?.id || !known(pane.id)) return null;
  return { id: pane.id, review: pane.look === "review" };
}

export function followed(view, known) {
  return view?.name === "inbox" && view.task && known(view.task) ? view.task : "";
}

export function placeOf(view, known) {
  const face = facing(view, known);
  const task = followed(view, known);
  if (task) return `inbox:${task}`;
  return face ? `${face.review ? "review" : "task"}:${face.id}` : "new";
}

export function hasRepos(card) {
  return card.trees ? card.trees.length > 0 : Boolean(card.repo);
}

export function actionsFor(card) {
  if (!card) return [];
  const running = card.state === "running";
  const list = [];
  if (card.column === "backlog" && !running && card.project) list.push("plan");
  if (running) list.push("stop");
  if (card.worktree && hasRepos(card) && !card.pull && !running) list.push("pull");
  return list;
}

export function placeholderOf({ card, review, running, reply }, name) {
  if (!card) return t("Describe a task");
  if (reply) return t("Reply to {}", nameOf(card));
  if (review) return t("Note for {}", name);
  if (running) return t("Queue a message");
  return t("Message {}", name);
}

export function stageOf(card) {
  return STAGES[reachOf(card)]?.stage || "brief";
}

export function toneOf(card) {
  if (!card) return "";
  const tone = stageTone(card, stagesOf(card)[reachOf(card)]);
  return tone === "need" || tone === "fail" ? tone : "";
}

export function nameOf(card) {
  return card.key || card.title;
}

export function chipOf(card, review) {
  if (review && card.pull) return { pull: true, label: `#${card.pull.number}` };
  return { pull: false, label: nameOf(card) };
}

export function sentNote(card, running) {
  return running ? t("Queued for {}", nameOf(card)) : t("Sent to {}", nameOf(card));
}

export function marked(text, known) {
  const parts = [];
  let last = 0;
  for (const found of String(text).matchAll(/(^|\s)([#@/][\w./-]+)/g)) {
    const word = found[2];
    const from = found.index + found[1].length;
    if (!known(word)) continue;
    parts.push(text.slice(last, from), { mark: word });
    last = from + word.length;
  }
  parts.push(text.slice(last));
  return parts.filter((part) => part !== "");
}
