import { h } from "./dom.js";
import { t } from "./words.js";

export const METHODS = ["merge", "squash", "rebase"];
export const SPLIT_AT = 760;
export const REACTIONS = [
  ["+1", "👍"],
  ["eyes", "👀"],
  ["heart", "❤️"],
  ["hooray", "🎉"],
  ["rocket", "🚀"],
];

export function openThreads(threads) {
  return (threads || []).filter((thread) => !thread.resolved && thread.comments?.length);
}

export function pending(thread) {
  return !thread.resolved && Number(thread.rev) > Number(thread.sent || 0) && thread.comments?.length > 0;
}

export function chipsOf(reactions, me) {
  return REACTIONS.filter(([kind]) => reactions?.[kind]?.length).map(([kind, emoji]) => ({ kind, emoji, count: reactions[kind].length, mine: reactions[kind].some((who) => who.id === me), names: reactions[kind].map((who) => who.name || "") }));
}

export function fingerprint(text) {
  let hash = 5381;
  for (let at = 0; at < text.length; at++) hash = ((hash * 33) ^ text.charCodeAt(at)) >>> 0;
  return `${text.length.toString(36)}-${hash.toString(36)}`;
}

export function totals(files) {
  return files.reduce((sum, file) => ({ added: sum.added + file.added, removed: sum.removed + file.removed }), { added: 0, removed: 0 });
}

export function viewedNow(saved, files) {
  const kept = {};
  for (const file of files) if (saved?.[file.path] === fingerprint(file.text)) kept[file.path] = saved[file.path];
  return kept;
}

export function rowsOf(tokens) {
  const rows = [];
  let at = 0;
  while (at < tokens.length) {
    const token = tokens[at];
    if (token.line.kind === "ctx") {
      rows.push({ left: token, right: token });
      at += 1;
      continue;
    }
    const removed = [];
    const added = [];
    while (at < tokens.length && tokens[at].line.kind === "del") removed.push(tokens[at++]);
    while (at < tokens.length && tokens[at].line.kind === "add") added.push(tokens[at++]);
    for (let index = 0; index < Math.max(removed.length, added.length); index++) rows.push({ left: removed[index] || null, right: added[index] || null });
  }
  return rows;
}

export function anchorOf(line) {
  return line.kind === "del" ? { side: "old", line: line.old } : { side: "new", line: line.new };
}

export function keyOf(anchor) {
  return `${anchor.side}:${anchor.line}`;
}

export function openOn(threads, path, anchor) {
  return (threads || []).find((thread) => !thread.outdated && !thread.resolved && thread.path === path && keyOf(thread) === keyOf(anchor)) || null;
}

export function mergeBlocked(card, may) {
  if (!may.drive) return t("Your role may not merge");
  const pull = card?.pull;
  if (!pull) return t("There is no pull request yet");
  if (pull.state === "MERGED") return t("Already merged");
  if (pull.state === "CLOSED") return t("The pull request is closed");
  if (pull.checks === "failing") return t("Checks are failing");
  if (pull.checks === "pending") return t("Checks are still running");
  return "";
}

export function sendBlocked(count, may) {
  if (!may.drive) return t("Your role may not message the agent");
  if (!count) return t("Add a note on a changed line first");
  return "";
}

export function approveBlocked(card, may) {
  if (!may.drive) return t("Your role may not close tasks");
  if (card?.column === "done") return t("Already done");
  return "";
}

export function deliverBlocked(card, may) {
  if (!may.drive) return t("Your role may not open pull requests");
  if (card?.state === "running") return t("Wait for the agent to finish");
  if (card?.state === "waiting") return t("Answer the agent first");
  return "";
}

export function bubblesView(threads, { face, waiting, onReveal }) {
  return h(
    "ol.rv-queue",
    {},
    threads.map((thread) => {
      const first = thread.comments[0];
      const sent = !waiting(thread);
      return h(
        `li.rv-bubble-row${sent ? ".sent" : ""}`,
        {},
        face(first.by),
        h(
          "button.rv-bubble",
          { type: "button", "data-focus": `bubble:${thread.id}`, "data-tip": `${thread.path.split("/").pop()}:${thread.line}${sent ? ` · ${t("Sent")}` : ""}`, onclick: () => onReveal(thread) },
          h("span.rv-bubble-text", {}, first.text),
        ),
      );
    }),
  );
}
