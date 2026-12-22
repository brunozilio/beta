import { effortLabel, modelLabel } from "./models.js";
import { t } from "./words.js";

export function tokenAt(text, caret, signs) {
  const before = text.slice(0, caret);
  const found = before.match(/(?:^|\s)([@#])([\w./-]*)$/) || before.match(/(?:^|\s)(\/)([\w-]*)$/);
  if (!found || !signs.includes(found[1])) return null;
  return { sign: found[1], start: caret - found[2].length - 1, query: found[2] };
}

export function replaced(text, token, caret, word) {
  const head = text.slice(0, token.start) + word;
  return { text: head + text.slice(caret), caret: head.length };
}

export function titled(text) {
  const [title, ...rest] = text.split("\n");
  return { title: title.trim(), description: rest.join("\n").trimEnd() };
}

export function sendable({ text, images, titled: needsTitle }) {
  return Boolean(text.trim() || (images && !needsTitle));
}

export function buttonOf(draft) {
  if (sendable(draft)) return "send";
  return draft.running ? "stop" : "off";
}

export function commandGroups({ actions, entries, skills, model, effort }) {
  const actionRows = actions.map((action) => ({ kind: "action", value: action.id, label: action.label, side: action.word, match: action.word, mark: action.id, run: action.run }));
  const skillRows = skills.map(([name, note]) => ({ kind: "skill", value: name, label: `/${name}`, note, code: true, mark: "spark" }));
  const commandRows = entries.map((entry) => ({ kind: "command", value: entry.name, label: `/${entry.name}`, note: entry.description, code: true, mark: "terminal" }));
  return [
    { label: t("Actions"), items: actionRows },
    {
      label: t("Model"),
      items: [
        { kind: "model", label: t("Switch model"), side: modelLabel(model), match: "/model", mark: "bolt" },
        { kind: "effort", label: t("Effort"), side: effortLabel(effort), match: "/effort", mark: "gauge" },
      ],
    },
    { label: t("Skills"), items: skillRows },
    { label: t("Commands"), items: commandRows },
  ].filter((group) => group.items.length);
}

export function matching(groups, query) {
  const wanted = String(query || "").trim().toLowerCase();
  if (!wanted) return groups;
  const fits = (item) => [item.label, item.note, item.match].some((each) => String(each || "").toLowerCase().includes(wanted));
  return groups.map((group) => ({ ...group, items: group.items.filter(fits) })).filter((group) => group.items.length);
}

export function queueKey({ key, shift, command, empty, queued }) {
  if (!queued || shift) return null;
  if (key === "Enter" && command && empty) return "now";
  if (key === "ArrowUp" && !command && empty) return "edit";
  return null;
}

export function editedText(taken, typed) {
  return typed.trim() ? `${taken}\n${typed}` : taken;
}

export function createDrafts() {
  const slots = new Map();
  let at = slotOf("");

  function slotOf(key) {
    if (!slots.has(key)) slots.set(key, { key, draft: { text: "", images: [] } });
    return slots.get(key);
  }

  return {
    held: () => at,
    turn(key, draft) {
      if (key === at.key) return null;
      at.draft = draft;
      at = slotOf(key);
      return at.draft;
    },
    carry(key, draft) {
      if (key === at.key) return null;
      const waiting = slotOf(key).draft;
      slots.delete(at.key);
      at.key = key;
      slots.set(key, at);
      if (!waiting.text && !waiting.images.length) return null;
      return { text: draft.text.trim() ? editedText(waiting.text, draft.text) : waiting.text, images: [...waiting.images, ...draft.images] };
    },
    texts(draft) {
      at.draft = draft;
      return [...slots.values()].filter((each) => each.draft.text.trim()).map((each) => [each.key, each.draft.text]);
    },
    fill(texts, draft) {
      at.draft = draft;
      for (const [key, text] of texts) {
        const slot = slotOf(key);
        slot.draft = { ...slot.draft, text: editedText(text, slot.draft.text) };
      }
      return at.draft;
    },
    give(slot, draft, change) {
      const to = slotOf(slot.key);
      if (to === at) return change(draft);
      to.draft = change(to.draft);
      return null;
    },
  };
}

export function pictured(images) {
  return (images || []).map((image) => `data:${image.type};base64,${image.data}`);
}

export function changedRows(before, after) {
  const now = new Set(after.map((row) => row.id));
  const was = new Set(before);
  return { leaving: before.filter((id) => !now.has(id)), entering: after.filter((row) => !was.has(row.id)).map((row) => row.id) };
}
