import { EFFORTS, effortLabel, modelLabel } from "./models.js";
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
  return { title: title.trim(), description: rest.join("\n").trim() };
}

export function sendable({ text, images, titled: needsTitle }) {
  return Boolean(text.trim() || (images && !needsTitle));
}

export function buttonOf(draft) {
  if (sendable(draft)) return "send";
  return draft.running ? "stop" : "off";
}

export function commandGroups({ actions, entries, skills, model, effort }) {
  const skillRows = skills.map(([name, note]) => ({ kind: "skill", value: name, label: `/${name}`, note, icon: "sparkle" }));
  const commandRows = entries.map((entry) => ({ kind: "command", value: entry.name, label: `/${entry.name}`, note: entry.description, icon: "terminal" }));
  return [
    { label: t("Actions"), items: actions.map((action) => ({ kind: "action", label: action.name, note: action.description, icon: action.icon || "play", run: action.run })) },
    {
      label: t("Model"),
      items: [
        { kind: "model", label: t("Model"), side: modelLabel(model), icon: "sliders" },
        { kind: "effort", label: t("Effort"), side: effortLabel(effort), icon: "sliders" },
      ],
    },
    { label: t("Commands"), items: commandRows },
    { label: t("Skills"), items: skillRows },
  ].filter((group) => group.items.length);
}

export function effortGroups(effort) {
  return [{ label: t("Effort"), items: EFFORTS.map((each) => ({ kind: "pickEffort", value: each.value, label: each.label(), on: each.value === effort })) }];
}
