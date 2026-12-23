import { ago, h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { avatar } from "./avatar.js";
import { state } from "./app.js";
import { byAgent, writerFace, writerName, writerText } from "./findings.js";
import { chipsOf, REACTIONS } from "./reviewfiles.js";
import { t } from "./words.js";

const SMILE = '<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="6.3"/><path d="M5.5 9.5c.6.9 1.5 1.4 2.5 1.4s1.9-.5 2.5-1.4M6 6.3v.5M10 6.3v.5"/></svg>';

const writer = (by) => (typeof by === "string" ? { name: by } : by || {});
const named = (by) => writer(by).name || t("Someone");

export const face = (by, label = false) => avatar(writer(by), { tag: "span.avatar", people: state.people, label });

function picker(onPick) {
  let open = null;
  const button = h("button.rv-react.add", { type: "button", "aria-label": t("React"), "aria-haspopup": "menu", "aria-expanded": "false", "data-tip": t("React"), "data-side": "top", html: SMILE, onclick: () => (open ? close(false) : show()) });
  const root = h("span.rv-pick", {}, button);

  function close(back) {
    if (!open) return;
    open.remove();
    open = null;
    button.setAttribute("aria-expanded", "false");
    button.classList.remove("on");
    button.setAttribute("data-tip", t("React"));
    document.removeEventListener("pointerdown", away, true);
    document.removeEventListener("keydown", key, true);
    if (back) button.focus({ preventScroll: true });
  }

  function away(event) {
    if (!root.contains(event.target)) close(false);
  }

  function key(event) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    close(true);
  }

  function show() {
    const choices = REACTIONS.map(([kind, emoji]) => h("button", { type: "button", role: "menuitem", "aria-label": t("React with {}", emoji), onclick: () => (close(true), onPick(kind)) }, emoji));
    open = h("span.rv-picker", { role: "menu", "aria-label": t("React") }, choices);
    root.append(open);
    button.setAttribute("aria-expanded", "true");
    button.classList.add("on");
    button.removeAttribute("data-tip");
    document.addEventListener("pointerdown", away, true);
    document.addEventListener("keydown", key, true);
    choices[0].focus({ preventScroll: true });
  }

  return root;
}

function chipsView(comment, ctx) {
  const chips = chipsOf(comment.reactions, ctx.me).map((chip) => ({ ...chip, names: chip.names.map((name) => name || t("Someone")) }));
  if (!chips.length) return null;
  return h(
    "div.rv-reacts",
    {},
    chips.map((chip) =>
      h(
        `button.rv-react${chip.mine ? ".mine" : ""}`,
        { type: "button", "aria-pressed": String(chip.mine), "aria-disabled": ctx.can ? null : "true", "aria-label": `${chip.emoji} ${chip.count}`, "data-tip": chip.names.join(", "), "data-side": "top", onclick: () => ctx.can && ctx.onReact(comment, chip.kind) },
        h("span", { "aria-hidden": "true" }, chip.emoji),
        String(chip.count),
      ),
    ),
  );
}

function commentView(comment, ctx) {
  const mine = ctx.can && writer(comment.by).id === ctx.me;
  const editing = ctx.editing === comment.id;
  const tools = mine && !editing
    ? h(
        "span.rv-cm-tools",
        {},
        h("button.icon-btn", { type: "button", "data-tip": t("Edit comment"), "aria-label": t("Edit comment"), onclick: () => ctx.onEdit(comment) }, glyph("pencil", 14)),
        h("button.icon-btn", { type: "button", "data-tip": t("Remove comment"), "aria-label": t("Remove comment"), onclick: () => ctx.onRemove(comment) }, glyph("cross", 14)),
      )
    : null;
  const at = comment.at ? h("time", { datetime: new Date(comment.at).toISOString() }, ago(comment.at)) : null;
  return h(
    `li.rv-cm${ctx.fresh?.(comment) ? ".rv-fresh" : ""}`,
    { id: `rv-cm-${comment.id}` },
    comment.from ? writerFace(comment) : face(comment.by),
    h(
      "div.rv-cm-body",
      {},
      h("p.rv-cm-meta", {}, h("b", {}, comment.from ? writerName(comment) : named(comment.by)), comment.from && !byAgent(comment) ? h("span.rv-from", {}, t("Reviewer")) : null, at, comment.edited ? h("span.rv-edited", {}, t("edited")) : null, ctx.can && !editing ? picker((kind) => ctx.onReact(comment, kind)) : null, tools),
      editing ? ctx.editor(comment) : comment.from ? writerText(comment) : h("p.rv-cm-text", {}, comment.text),
      chipsView(comment, ctx),
    ),
  );
}

function replyView(thread, ctx) {
  const field = h("input.rv-reply", {
    value: ctx.drafts.get(thread.id) || "",
    placeholder: t("Reply"),
    "aria-label": t("Reply"),
    enterkeyhint: "send",
    "data-focus": `reply:${thread.id}`,
    oninput: (event) => ctx.drafts.set(thread.id, event.target.value),
    onkeydown: (event) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      event.target.blur();
    },
  });
  const send = (event) => {
    event.preventDefault();
    const text = field.value.trim();
    if (text) ctx.onReply(text);
  };
  return h("form.rv-thread-foot", { onsubmit: send }, field, h("button.btn.ghost.rv-resolve", { type: "button", onclick: () => ctx.onResolve(true) }, glyph("check", 14), t("Resolve")));
}

export function threadView(thread, ctx) {
  if (thread.resolved) {
    const first = thread.comments?.[0];
    const count = thread.comments?.length || 0;
    return h(
      "button.rv-resolved",
      { type: "button", id: `rv-thread-${thread.id}`, "aria-disabled": ctx.can ? null : "true", "data-tip": ctx.can ? t("Reopen") : null, "data-side": "top", onclick: () => ctx.can && ctx.onResolve(false) },
      glyph("check", 14),
      h("span", {}, t("Resolved")),
      h("span.rv-resolved-text", {}, first?.text || ""),
      h("span.rv-resolved-n", { "aria-label": t("{} comments", count) }, String(count)),
    );
  }
  return h(
    "div.rv-thread",
    { id: `rv-thread-${thread.id}` },
    thread.outdated ? h("p.rv-outdated", {}, h("span.rv-badge.rv-stale", {}, t("Outdated")), h("code", {}, thread.code || "")) : null,
    h("ul", {}, (thread.comments || []).map((comment) => commentView(comment, ctx))),
    ctx.can ? replyView(thread, ctx) : null,
  );
}

export function composerView({ text, by, line, saving = "", focusKey = "compose", focus = true, onInput, onSave, onCancel }) {
  const save = () => field.value.trim() && onSave(field.value.trim());
  const field = h("textarea", {
    rows: 2,
    value: text,
    placeholder: t("Comment"),
    "aria-label": line ? t("Comment on line {}", line) : t("Comment"),
    "data-focus": focusKey,
    oninput: (event) => {
      onInput(event.target.value);
      button.disabled = !event.target.value.trim();
    },
    onkeydown: (event) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onCancel();
      } else if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
        event.preventDefault();
        save();
      }
    },
  });
  const button = h("button.btn.primary", { type: "button", disabled: !String(text).trim(), onclick: save }, saving || t("Comment"), h("kbd", { "aria-hidden": "true" }, "⌘↵"));
  const box = h(
    "div.rv-note",
    {},
    by ? face(by) : null,
    h("div.rv-note-box", {}, field, h("div.rv-note-foot", {}, h("button.btn.ghost", { type: "button", onclick: onCancel }, t("Cancel"), h("kbd", { "aria-hidden": "true" }, t("Esc"))), button)),
  );
  requestAnimationFrame(() => {
    if (!focus || !field.isConnected) return;
    field.focus({ preventScroll: true });
    field.setSelectionRange(field.value.length, field.value.length);
  });
  return box;
}

export function talkView({ side, children }) {
  return h(`div.rv-talk.${side}`, {}, h("div.rv-talk-in", {}, children));
}
