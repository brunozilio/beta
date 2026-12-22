import { h } from "./dom.js";
import { commentable, commentList } from "./comments.js";
import { glyph } from "./glyphs.js";
import { acceptSaid, emptied } from "./planedit.js";
import { many, t } from "./words.js";

export function verdictKey(key, { approve, drive, keeping }) {
  if (keeping) return null;
  const pressed = key.toLowerCase();
  if (pressed === "y" && approve) return "accept";
  if (pressed === "n" && drive) return "keep";
  return null;
}

function form(view, { onKeep, onClose }) {
  const comments = view.comments || [];
  const field = h("input.input.verdict-input", {
    value: view.feedback || "",
    placeholder: t("What should change?"),
    "aria-label": t("What should change?"),
    oninput: (event) => {
      view.feedback = event.target.value;
      send.disabled = !ready();
    },
    onkeydown: (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        if (ready()) onKeep(view.feedback.trim());
      }
      if (event.key === "Escape" && !comments.length) {
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }
    },
  });
  const ready = () => Boolean((view.feedback || "").trim() || comments.length);
  const send = h("button.btn.primary", { type: "button", disabled: !ready(), onclick: () => ready() && onKeep((view.feedback || "").trim()) }, comments.length ? many("Send {} comment", "Send {} comments", comments.length) : t("Send"), h("kbd", {}, "↵"));
  return h("div.verdict-note", {}, field, send, comments.length ? null : h("button.say.quiet", { type: "button", onclick: onClose }, t("Cancel")));
}

export function verdictOf(view, may, { draft = null, onAccept, onKeep, onOpen, onClose, repaint }) {
  const comments = view.comments || [];
  const writing = may.drive && (view.keeping || comments.length > 0);
  return h(
    "div.verdict",
    {},
    comments.length
      ? commentList(comments, (index) => {
          comments.splice(index, 1);
          repaint();
        })
      : null,
    writing
      ? form(view, { onKeep, onClose })
      : h(
          "div.actions",
          {},
          may.approve ? h("button.say.yes", { type: "button", disabled: emptied(draft), onclick: onAccept }, glyph("check"), h("span.say-text", {}, acceptSaid(draft)), h("kbd", {}, "Y")) : null,
          may.drive ? h("button.say", { type: "button", onclick: onOpen }, t("Keep planning"), h("kbd", {}, "N")) : null,
        ),
  );
}

export function judgeable(node, view, may, repaint) {
  const holder = node?.querySelector(".prop-card");
  const prose = holder?.querySelector(".prop-body");
  if (!prose) return null;
  if (may.drive) holder.append(commentable(prose, view, repaint));
  return holder;
}
