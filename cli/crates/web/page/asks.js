import { el, prose } from "./dom.js";

function permission(ask, { words, may, reply }) {
  const give = (allow, always) => () => reply(ask.id, always ? { allow, always } : { allow });
  return el(
    "section",
    { class: "ask", "aria-label": words.permission },
    el("h2", {}, words.permission, " ", el("code", {}, ask.tool)),
    ask.reason ? el("p", { class: "reason" }, ask.reason) : null,
    el("pre", { tabindex: "0" }, ask.preview ?? JSON.stringify(ask.input, null, 2)),
    may.approve
      ? el(
          "div",
          { class: "row" },
          el("button", { class: "main", onclick: give(true) }, words.allow),
          may.drive && !ask.reason ? el("button", { onclick: give(true, true) }, words.always) : null,
          el("button", { onclick: give(false) }, words.deny),
        )
      : null,
  );
}

function question(ask, { words, may, reply }) {
  const form = el(
    "form",
    {
      class: "ask",
      onsubmit: (event) => {
        event.preventDefault();
        const answers = ask.questions.map((_, at) => {
          const picked = [...form.querySelectorAll(`[name="q${at}"]:checked`)].map((each) => each.value);
          const other = form.elements[`o${at}`].value.trim();
          return other ? [...(ask.questions[at].multi ? picked : []), other] : picked;
        });
        if (answers.every((each) => each.length > 0)) reply(ask.id, { answers });
      },
    },
    ask.questions.map((each, at) =>
      el(
        "fieldset",
        { disabled: !may.drive },
        el("legend", {}, each.text),
        each.choices.map((choice) =>
          el("label", {}, el("input", { type: each.multi ? "checkbox" : "radio", name: `q${at}`, value: choice.label }), el("span", {}, choice.label, choice.description ? el("small", {}, choice.description) : null)),
        ),
        el("input", { type: "text", name: `o${at}`, "aria-label": words.other, placeholder: words.other }),
      ),
    ),
    may.drive ? el("div", { class: "row" }, el("button", { class: "main" }, words.answer)) : null,
  );
  return form;
}

function review(ask, { words, may, reply }) {
  const change = el("textarea", { rows: "2", "aria-label": words.change, placeholder: words.change });
  const asked = () => change.value.trim() && reply(ask.id, { verdict: "change", text: change.value.trim() });
  return el(
    "section",
    { class: "ask", "aria-label": words.review },
    el("h2", {}, words.review),
    el("div", { class: "plan", tabindex: "0" }, ask.pages.map((page) => [page.name ? el("h3", {}, page.name) : null, prose(page.text)]).flat(2)),
    may.drive
      ? [
          change,
          el(
            "div",
            { class: "row" },
            el("button", { class: "main", onclick: () => reply(ask.id, { verdict: "manual" }) }, words.approve),
            el("button", { onclick: () => reply(ask.id, { verdict: "bypass" }) }, words.bypass),
            el("button", { onclick: asked }, words.change),
          ),
        ]
      : null,
  );
}

const KINDS = { permission, question, review };

export function asked(ask, context) {
  return KINDS[ask.type](ask, context);
}
