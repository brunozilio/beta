import { h, icon, split, relative } from "./dom.js";
import { highlight, languageOf } from "./md.js";
import { around, many, t } from "./words.js";

const EDITS = new Set(["Edit", "Write", "NotebookEdit", "MultiEdit"]);

export function pendingAsk(card) {
  for (let index = card.items.length - 1; index >= 0; index -= 1) {
    const item = card.items[index];
    if (item.kind === "ask" && item.status === "pending" && item.ask !== "review") return item;
  }
  return null;
}

function lines(text) {
  return String(text ?? "").split("\n");
}

function diffRows(removed, added, language, limit = 18) {
  const rows = [...removed.map((line) => ["del", "-", line]), ...added.map((line) => ["add", "+", line])];
  const depth = { value: 0 };
  return h(
    "div.mini-diff.ask-diff",
    {},
    rows.slice(0, limit).map(([kind, sign, line]) => h(`div.row.${kind}`, {}, h("span.sign", {}, sign), h("span", { html: highlight(line, language, depth) || " " }))),
    rows.length > limit ? h("div.more", {}, many("{} more line", "{} more lines", rows.length - limit)) : null,
  );
}

function permissionBody(ask, root) {
  const input = ask.input || {};
  if (EDITS.has(ask.tool)) {
    const shown = relative(String(input.file_path ?? input.notebook_path ?? ""), root);
    const { base, dir } = split(shown);
    const removed = ask.tool === "Write" ? [] : lines(input.old_string);
    const added = ask.tool === "Write" ? lines(input.content) : lines(input.new_string);
    return {
      title: ask.tool === "Write" ? around("Create {}?", h("code", {}, base)) : around("Edit {}?", h("code", {}, base)),
      sub: [h("span", {}, dir || "./"), h("span.diffstat.bare", {}, h("span.plus", {}, `+${added.length}`), h("span.minus", {}, `-${removed.length}`))],
      detail: diffRows(removed, added, languageOf(shown)),
      always: t("Yes, allow all edits this session"),
    };
  }
  if (ask.tool === "Bash" || ask.tool === "REPL") {
    const command = ask.tool === "REPL" ? input.code : input.command;
    return {
      title: [t("Run this command?")],
      sub: [h("span", {}, input.description || ask.reason || "")],
      detail: h("div.term", {}, h("span.prompt", {}, ask.tool === "REPL" ? "› " : "$ "), String(command ?? "")),
      always: null,
    };
  }
  const preview = ask.preview || JSON.stringify(input, null, 2);
  return {
    title: around("Use {}?", h("code", {}, ask.tool)),
    sub: [h("span", {}, ask.reason || "")],
    detail: h("pre.ask-preview", {}, String(preview).slice(0, 4000)),
    always: null,
  };
}

export function permissionMenu(ask) {
  const body = permissionBody(ask, "");
  return [
    { id: "yes", label: t("Yes") },
    body.always || ask.always ? { id: "always", label: body.always || t("Always allow {}", ask.always) } : null,
    { id: "no", label: t("No"), hint: t("Esc") },
  ].filter(Boolean);
}

export function permissionCard(ask, root, menu) {
  const body = permissionBody(ask, root);
  return h(
    "div.ask",
    {},
    h("div.ask-head", {}, h("h2", {}, ...body.title)),
    h("div.ask-sub", {}, ...body.sub),
    body.detail,
    menu,
  );
}

export function questionCard(ask, picked, others, onPick, onOther, onSubmit) {
  const questions = ask.questions || [];
  const single = questions.length === 1 && !questions[0].multi;
  return h(
    "div.ask",
    {},
    questions.map((question, index) => {
      const chosen = picked[index] || new Set();
      return h(
        "div.question",
        {},
        h("div.ask-head", {}, h("span.q-tag", {}, question.header || t("Question")), h("h2", {}, question.text)),
        h(
          "div.choices",
          { role: question.multi ? "group" : "listbox" },
          question.choices.map((choice, at) =>
            h(
              `button.choice${chosen.has(choice.label) ? ".on" : ""}`,
              { role: "option", "aria-selected": String(chosen.has(choice.label)), onclick: () => onPick(index, choice.label, single) },
              h("span.num", {}, question.multi ? (chosen.has(choice.label) ? "☒" : "☐") : at + 1),
              h("span.choice-text", {}, h("span", {}, choice.label), choice.description ? h("span.choice-about", {}, choice.description) : null),
            ),
          ),
          onOther
            ? h(
                `label.choice.field${(others[index] || "").trim() ? ".on" : ""}`,
                {},
                h("span.num", {}, question.choices.length ? question.choices.length + 1 : "›"),
                h("input", {
                  value: others[index] || "",
                  placeholder: question.choices.length ? t("Other") : t("Type your answer"),
                  "aria-label": t("Answer to {}", question.header || question.text),
                  oninput: (event) => onOther(index, event.target.value),
                  onkeydown: (event) => event.key === "Enter" && onSubmit(),
                }),
              )
            : null,
        ),
      );
    }),
    h(
      "div.ask-actions",
      {},
      h("span.ask-esc", {}, t("Esc to cancel")),
      single ? null : h("button.btn.primary", { onclick: onSubmit }, t("Submit")),
    ),
  );
}

export function answersOf(ask, picked, others) {
  return (ask.questions || []).map((_question, index) => {
    const other = (others[index] || "").trim();
    return [...(picked[index] || [])].concat(other ? [other] : []);
  });
}

export function askedLine(item, root) {
  const input = item.input || {};
  if (item.ask === "permission") {
    const target = input.file_path ? relative(String(input.file_path), root) : input.command ? String(input.command).split("\n")[0].slice(0, 80) : item.tool;
    return [h("span.verb", {}, item.status === "expired" ? t("Not answered") : item.answer || t("Answered")), h("span.what", {}, `${item.tool} ${target}`)];
  }
  if (item.ask === "question") {
    const asked = (item.questions || []).map((question) => question.header || question.text).join(", ");
    return [h("span.verb", {}, t("Asked")), h("span.what", {}, item.status === "expired" ? t("{} · not answered", asked) : item.answer || asked)];
  }
  return null;
}

export { icon };
