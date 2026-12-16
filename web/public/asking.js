import { h, icon, split, relative } from "./dom.js";
import { highlight, languageOf } from "./md.js";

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
    rows.length > limit ? h("div.more", {}, `${rows.length - limit} more lines`) : null,
  );
}

function permissionBody(ask, root) {
  const input = ask.input || {};
  if (EDITS.has(ask.tool)) {
    const shown = relative(String(input.file_path ?? input.notebook_path ?? ""), root);
    const { base, dir } = split(shown);
    const removed = ask.tool === "Write" ? [] : lines(input.old_string);
    const added = ask.tool === "Write" ? lines(input.content) : lines(input.new_string);
    const verb = ask.tool === "Write" ? "Create" : "Make this edit to";
    return {
      title: [`${verb} `, h("code", {}, base), "?"],
      sub: [h("span", {}, dir || "./"), h("span.diffstat.bare", {}, h("span.plus", {}, `+${added.length}`), h("span.minus", {}, `-${removed.length}`))],
      detail: diffRows(removed, added, languageOf(shown)),
      always: "Yes, allow all edits this session",
    };
  }
  if (ask.tool === "Bash" || ask.tool === "REPL") {
    const command = ask.tool === "REPL" ? input.code : input.command;
    return {
      title: ["Allow the agent to run this command?"],
      sub: [h("span", {}, input.description || ask.reason || "")],
      detail: h("div.term", {}, h("span.prompt", {}, ask.tool === "REPL" ? "› " : "$ "), String(command ?? "")),
      always: null,
    };
  }
  const preview = ask.preview || JSON.stringify(input, null, 2);
  return {
    title: ["Allow the agent to use ", h("code", {}, ask.tool), "?"],
    sub: [h("span", {}, ask.reason || "")],
    detail: h("pre.ask-preview", {}, String(preview).slice(0, 4000)),
    always: null,
  };
}

export function permissionMenu(ask) {
  const body = permissionBody(ask, "");
  return [
    { id: "yes", label: "Yes" },
    body.always ? { id: "always", label: body.always } : null,
    { id: "no", label: "No", hint: "Esc" },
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
        h("div.ask-head", {}, h("span.q-tag", {}, question.header || "Question"), h("h2", {}, question.text)),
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
          h(
            `label.choice.field${(others[index] || "").trim() ? ".on" : ""}`,
            {},
            h("span.num", {}, question.choices.length ? question.choices.length + 1 : "›"),
            h("input", {
              value: others[index] || "",
              placeholder: question.choices.length ? "Other" : "Type your answer",
              "aria-label": `Answer to ${question.header || question.text}`,
              oninput: (event) => onOther(index, event.target.value),
              onkeydown: (event) => event.key === "Enter" && onSubmit(),
            }),
          ),
        ),
      );
    }),
    h(
      "div.ask-actions",
      {},
      h("span.ask-esc", {}, "Esc to cancel"),
      single ? null : h("button.btn.primary", { onclick: onSubmit }, "Submit answers"),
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
    return [h("span.verb", {}, item.status === "expired" ? "Not answered" : item.answer || "Answered"), h("span.what", {}, `${item.tool} ${target}`)];
  }
  if (item.ask === "question") {
    const asked = (item.questions || []).map((question) => question.header || question.text).join(", ");
    return [h("span.verb", {}, "Asked"), h("span.what", {}, item.status === "expired" ? `${asked} · not answered` : item.answer || asked)];
  }
  return null;
}

export { icon };
