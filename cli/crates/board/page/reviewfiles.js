import { h } from "./dom.js";
import { t } from "./words.js";

export const METHODS = ["merge", "squash", "rebase"];
export const SPLIT_AT = 760;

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

export function queued(notes) {
  return notes.filter((note) => !note.sent);
}

export function stale(notes, files) {
  const prints = new Map(files.map((file) => [file.path, fingerprint(file.text)]));
  return notes.filter((note) => !note.sent || prints.get(note.path) === note.print);
}

function quoted(note, index) {
  const where = note.side === "old" ? `${note.path}, removed line ${note.line}` : `${note.path}, line ${note.line}`;
  const code = String(note.code || "").trim();
  const lines = [`${index + 1}. ${where}:`];
  if (code) lines.push(`   > ${code.slice(0, 300)}`);
  for (const each of String(note.text).trim().split("\n")) lines.push(`   ${each}`);
  return lines.join("\n");
}

export function messageOf(notes, requested = false) {
  const head = requested ? "Changes are requested before this can be merged. Address each review note below, then say what you changed." : "Review notes on your changes. Address each one, then say what you changed.";
  return [head, ...notes.map(quoted)].join("\n\n");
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
  return "";
}

export function bubblesView(notes, { face, onReveal }) {
  return h(
    "ol.rv-queue",
    {},
    notes.map((note) =>
      h(
        "li.rv-bubble-row",
        {},
        face(note.by),
        h("button.rv-bubble", { type: "button", "data-tip": `${note.path.split("/").pop()}:${note.line}`, onclick: () => onReveal(note) }, h("span.rv-bubble-text", {}, note.text)),
      ),
    ),
  );
}
