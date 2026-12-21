import { ago, h, icon } from "./dom.js";
import { glyph } from "./glyphs.js";
import { avatar } from "./avatar.js";
import { state } from "./app.js";
import { t } from "./words.js";

const writer = (by) => (typeof by === "string" ? { name: by } : by || {});

export const face = (by, label = false) => avatar(writer(by), { tag: "span.avatar", people: state.people, label });

function noteView(note, { onEdit, onRemove }) {
  const tools = note.sent
    ? h("span.rv-sent", {}, glyph("check", 12), t("Sent"))
    : h(
        "span.rv-cm-tools",
        {},
        h("button.icon-btn", { type: "button", "data-tip": t("Edit note"), "aria-label": t("Edit note"), onclick: () => onEdit(note) }, glyph("pencil", 14)),
        h("button.icon-btn", { type: "button", "data-tip": t("Remove note"), "aria-label": t("Remove note"), onclick: () => onRemove(note) }, icon("trash")),
      );
  return h(
    "li.rv-cm",
    { id: `rv-note-${note.id}` },
    face(note.by),
    h(
      "div.rv-cm-body",
      {},
      h("div.rv-cm-meta", {}, h("b", {}, writer(note.by).name || t("You")), h("time", { datetime: new Date(note.at).toISOString() }, ago(note.at)), tools),
      h("div.rv-cm-text", {}, note.text),
    ),
  );
}

export function composerView({ text, editing, by, onInput, onSave, onCancel }) {
  const field = h("textarea", {
    rows: 2,
    value: text,
    placeholder: t("Leave a note for the agent"),
    "aria-label": t("Note on this line"),
    oninput: (event) => {
      onInput(event.target.value);
      save.disabled = !event.target.value.trim();
    },
    onkeydown: (event) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onCancel();
      } else if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
        event.preventDefault();
        if (field.value.trim()) onSave(field.value.trim());
      }
    },
  });
  const save = h("button.btn.primary", { type: "button", disabled: !String(text).trim(), onclick: () => field.value.trim() && onSave(field.value.trim()) }, editing ? t("Save") : t("Add note"), h("kbd", { "aria-hidden": "true" }, "⌘↵"));
  const box = h(
    "div.rv-note",
    {},
    face(by),
    h("div.rv-note-box", {}, field, h("div.rv-note-foot", {}, h("button.btn.ghost", { type: "button", onclick: onCancel }, t("Cancel")), save)),
  );
  requestAnimationFrame(() => {
    if (!field.isConnected) return;
    field.focus({ preventScroll: true });
    field.setSelectionRange(field.value.length, field.value.length);
  });
  return box;
}

export function talkView({ side, notes, composer, handlers }) {
  const thread = notes.length ? h("ul.rv-thread", {}, notes.map((note) => noteView(note, handlers))) : null;
  return h(`div.rv-talk.${side}`, {},h("div.rv-talk-in", {}, thread, composer));
}
