import { h, split, relative } from "./dom.js";
import { codeCard, copyButton, delta } from "./diffblock.js";
import { glyph, working } from "./glyphs.js";
import { highlight, languageOf } from "./md.js";
import { within } from "./permitted.js";
import { around, t } from "./words.js";

const EDITS = new Set(["Edit", "Write", "NotebookEdit", "MultiEdit"]);

export function pendingAsk(card, from = null) {
  for (let index = card.items.length - 1; index >= 0; index -= 1) {
    const item = card.items[index];
    if (item.kind === "ask" && item.status === "pending" && item.ask !== "review" && (!from || item.from === from)) return item;
  }
  return null;
}

export function questionOf(card, ask) {
  const drawn = ask.drawing ? card.items.find((item) => item.id === ask.drawing)?.input : null;
  const open = drawn?.decisions?.[drawn.picks.indexOf(null)]?.name;
  return open || ask.questions?.[0]?.text || t("Has a question");
}

const READ = { tabindex: "0" };

function lines(text) {
  return String(text ?? "").split("\n");
}

function diffRows(removed, added, language) {
  const rows = [...removed.map((line) => ["del", "-", line]), ...added.map((line) => ["add", "+", line])];
  const depth = { value: 0 };
  return h(
    "div.snippet",
    READ,
    rows.map(([kind, sign, line]) => h(`div.snip.${kind}`, {}, h("span.s", {}, sign), h("span.t", { html: highlight(line, language, depth) || " " }))),
  );
}

export function commandLine(command, prompt = "$") {
  const words = String(command ?? "").split(" ");
  const kind = (word, at) => (at === 0 ? "tk-f" : word.startsWith("-") ? "tk-k" : words[at - 1]?.startsWith("--") ? "tk-s" : "");
  const piece = (word, at) => h(kind(word, at) ? `span.${kind(word, at)}` : "span", {}, at ? ` ${word}` : word);
  return h("code.cmdline", {}, h("span.cmd-prompt", { "aria-hidden": "true" }, prompt), h("span.cmd-text", {}, words.map(piece)));
}

function permissionBody(ask, root) {
  const input = ask.input || {};
  if (EDITS.has(ask.tool)) {
    const shown = relative(String(input.file_path ?? input.notebook_path ?? ""), root);
    const { base } = split(shown);
    const removed = input.old_string ? lines(input.old_string) : [];
    const added = lines({ Write: input.content, NotebookEdit: input.new_source }[ask.tool] ?? input.new_string);
    const how = [input.edit_mode, input.cell_id, input.replace_all ? "replace_all" : ""].filter(Boolean).join(" ");
    return {
      title: ask.tool === "Write" ? around("Create {}?", h("code", {}, base)) : around("Edit {}?", h("code", {}, base)),
      card: codeCard({ className: "asked", label: [h("span.code", {}, shown), how ? h("span.code", {}, how) : null, delta(added.length, removed.length)], copy: added.join("\n"), body: diffRows(removed, added, languageOf(shown)) }),
    };
  }
  if (ask.tool === "Bash" || ask.tool === "REPL") {
    const command = String((ask.tool === "REPL" ? input.code : input.command) ?? "");
    return {
      title: [t("Run this command?")],
      card: codeCard({ className: "asked", label: ask.tool.toLowerCase(), copy: command, body: commandLine(command, ask.tool === "REPL" ? "›" : "$") }),
    };
  }
  const preview = String(ask.preview || JSON.stringify(input, null, 2));
  return {
    title: around("Use {}?", h("code", {}, ask.tool)),
    card: codeCard({ className: "asked", label: h("span.code", {}, ask.tool), copy: preview, body: h("pre.ask-preview", READ, preview) }),
  };
}

export function alwaysOf(ask) {
  if (EDITS.has(ask.tool)) {
    const text = t("Yes, allow all edits this session");
    return { text, label: h("span.scope", {}, text) };
  }
  if (!ask.always) return null;
  return { text: t("Always allow {}", ask.always), label: h("span.scope", {}, around("Always allow {}", h("code", {}, ask.always))) };
}

export function permissionMenu(ask) {
  const always = alwaysOf(ask)?.text;
  return [
    { id: "yes", key: "Y", label: h("span.say.yes", {}, glyph("check"), t("Accept")) },
    { id: "no", key: "N", label: h("span.say.no", {}, glyph("cross"), t("Dismiss")) },
    always ? { id: "always", key: "A", label: h("span.say.always", {}, always) } : null,
  ].filter(Boolean);
}

export function permissionShown(ask, root) {
  if (ask.tool !== "Bash" && ask.tool !== "REPL") return permissionBody(ask, root).card;
  const input = ask.input || {};
  return h("div.cmd", READ, commandLine(String((ask.tool === "REPL" ? input.code : input.command) ?? ""), ask.tool === "REPL" ? "›" : "$"));
}

export function whyAsked(ask) {
  const said = (text) => (typeof text === "string" ? text.trim() : "");
  const [about, reason] = [said(ask.input?.description), said(ask.reason)];
  return {
    about: about ? h("p.ask-about", READ, about) : null,
    reason: reason ? h("div.ask-reason", { role: "note" }, glyph("shield"), h("p", READ, reason), ask.whole ? copyButton(ask.whole) : null) : null,
  };
}

export function permissionInline(ask, root, { choose, busy = "", offer = null }) {
  const body = permissionBody(ask, root);
  const always = alwaysOf(ask);
  const why = whyAsked(ask);
  const button = (id, look, label, key, mark) =>
    h(`button.say.${look}${busy === id ? ".sent" : ""}`, { type: "button", disabled: Boolean(busy), "aria-busy": String(busy === id), "data-tip": id === "always" ? always.text : null, "data-side": "top", onclick: () => choose(id) }, mark ? glyph(mark) : null, label, key ? h("kbd", {}, key) : null);
  return h(
    "section.ask-inline",
    { "aria-label": body.title.map((part) => (typeof part === "string" ? part : part.textContent)).join("") },
    why.about,
    body.card,
    why.reason,
    h("div.actions", {}, button("yes", "yes", t("Accept"), "Y", "check"), button("no", "no", t("Dismiss"), "N", "cross"), always ? button("always", "quiet.scoped", always.label, "", "") : null),
    offer,
  );
}

export function allowedSaid(ask, choice) {
  if (choice === "no") return t("Dismissed");
  if (choice === "always") return t("Always allowed");
  if (choice === "rule") return t("Always accepted");
  return ask.tool === "Bash" || ask.tool === "REPL" ? t("Command allowed") : t("Allowed");
}

export function questionKey(key, { count, writes }) {
  if (key === "Enter") return { submit: true };
  const digit = Number(key);
  if (!/^[1-9]$/.test(key)) return null;
  if (digit <= count) return { pick: digit - 1 };
  if (writes && digit === count + 1) return { other: true };
  return null;
}

let live = null;

function heard(event) {
  if (!live?.card.isConnected || live.busy || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
  if (event.target?.closest?.("input, textarea, [contenteditable]")) return;
  const at = live.target();
  const question = live.questions[at];
  const wanted = questionKey(event.key, { count: question.choices.length, writes: Boolean(live.onOther) });
  if (!wanted) return;
  if (wanted.submit && event.target?.closest?.("button, a")) return;
  event.preventDefault();
  if (wanted.submit) return live.ready() && live.onSubmit();
  if (wanted.other) return live.open(at);
  live.onPick(at, question.choices[wanted.pick].label, live.single);
}

export function questionCard(ask, picked, others, onPick, onOther, onSubmit, sending = null) {
  const questions = ask.questions || [];
  const single = questions.length === 1 && !questions[0].multi;
  const answered = (index) => (picked[index]?.size ?? 0) > 0 || Boolean((others[index] || "").trim());
  const ready = () => questions.some((_question, index) => answered(index));
  const busy = Boolean(sending);
  const clicked = sending?.label;
  const going = () => [working(), t("Sending…")];
  const submit = h("button.btn.primary", { type: "button", disabled: busy || !ready(), onclick: () => ready() && onSubmit() }, sending?.submit ? going() : [t("Submit"), h("kbd", {}, "↵")]);
  const fields = [];
  function open(index) {
    if (others[index] === undefined) onOther(index, "");
    const field = fields[index];
    if (!field) return;
    field.slot.replaceWith(field.label);
    field.input.focus();
  }
  function other(question, index) {
    const count = question.choices.length;
    const writing = others[index] !== undefined || !count;
    const text = others[index] || "";
    const filled = Boolean(text.trim()) && clicked === undefined;
    const filled = Boolean(text.trim()) && clicked === undefined;
    const input = h("input.askq-input", {
      value: text,
      readOnly: busy,
      readOnly: busy,
      placeholder: t("Type your answer"),
      "aria-label": question.header || question.text,
      spellcheck: "false",
      oninput: (event) => {
        onOther(index, event.target.value);
        label.classList.toggle("on", Boolean(event.target.value.trim()));
        submit.disabled = !ready();
      },
      onkeydown: (event) => event.key === "Enter" && (event.preventDefault(), ready() && onSubmit()),
    });
    const mark = question.multi ? glyph(filled ? "done" : "box") : glyph(filled ? "picked" : "radio");
    const label = h(`label.askq-opt.other.open${filled ? ".on" : ""}`, {}, h("span.askq-mark", {}, mark), input);
    if (writing) return label;
    const slot = h("button.askq-opt.other", { type: "button", disabled: busy, onclick: () => open(index) }, h("span.askq-mark", {}, glyph(question.multi ? "box" : "radio")), h("span.askq-text", {}, h("b", {}, t("Other"))), h("kbd", {}, String(count + 1)));
    fields[index] = { slot, label, input };
    return slot;
  }
  const card = h(
    "section.ask.askq",
    { "aria-label": questions[0]?.text || t("Question"), ...(busy && { "aria-busy": "true" }) },
    questions.map((question, index) => {
      const chosen = clicked === undefined ? picked[index] || new Set() : new Set([clicked]);
      return h(
        "div.question",
        {},
        h("span.askq-topic", {}, question.header || t("Question")),
        h("p.ask-q", {}, question.text),
        h(
          "div.askq-list",
          { role: question.multi ? "group" : "radiogroup", "aria-label": question.header || question.text },
          question.choices.map((choice, at) => {
            const on = chosen.has(choice.label);
            return h(
              `button.askq-opt${on ? ".on" : ""}`,
              { type: "button", role: question.multi ? "checkbox" : "radio", "aria-checked": String(on), disabled: busy, onclick: () => onPick(index, choice.label, single) },
              h("span.askq-mark", {}, glyph(question.multi ? (on ? "done" : "box") : on ? "picked" : "radio")),
              h("span.askq-text", {}, h("b", {}, choice.label), choice.description ? h("small", {}, choice.description) : null),
              on && clicked !== undefined ? h("span.askq-sending", {}, going()) : h("kbd", {}, String(at + 1)),
            );
          }),
          onOther ? other(question, index) : null,
        ),
      );
    }),
    h("div.actions", {}, submit, questions.some((question) => question.multi) ? h("span.askq-note", {}, t("Pick any")) : null),
  );
  const target = () => {
    const free = questions.findIndex((_question, index) => !answered(index));
    return free < 0 ? questions.length - 1 : free;
  };
  if (!live) document.addEventListener("keydown", heard);
  live = { card, busy, questions, single, target, ready, open, onPick, onOther, onSubmit };
  return card;
}

export function answersOf(ask, picked, others) {
  return (ask.questions || []).map((_question, index) => {
    const other = (others[index] || "").trim();
    return [...(picked[index] || [])].concat(other ? [other] : []);
  });
}

export function askedRow(item, root) {
  const input = item.input || {};
  const late = item.status === "expired";
  if (item.ask === "permission") {
    const target = input.file_path ? relative(String(input.file_path), root) : input.command ? within(input.command, root).split("\n")[0] : "";
    return { glyph: "shield", tone: late ? "fail" : "", lead: late ? t("Not answered") : item.answer || t("Answered"), code: [item.tool, target].filter(Boolean).join(" ") };
  }
  if (item.ask === "question") {
    const asked = (item.questions || []).map((question) => question.header || question.text).join(", ");
    return { glyph: "help", tone: late ? "fail" : "", lead: t("Asked"), dim: late ? t("{} · not answered", asked) : String(item.answer || asked).replace(/\n/g, " · ") };
  }
  return null;
}

export function askedDetail(item) {
  const answer = String(item.answer || "");
  return h(
    "div.askq-past",
    {},
    (item.questions || []).map((question) =>
      h("div", {}, h("p", {}, question.text), h("ul", {}, (question.choices || []).map((choice) => h(`li${answer.includes(choice.label) ? ".on" : ""}`, {}, choice.label)))),
    ),
  );
}
