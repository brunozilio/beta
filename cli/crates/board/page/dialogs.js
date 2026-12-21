import { h, icon } from "./dom.js";
import { t } from "./words.js";

const held = new Map();
const built = new Map();
const COLUMNS = /\S\s{2,}\S/;

function keep(item) {
  if (!held.has(item.id)) held.set(item.id, { hot: 0, filter: "", text: "", tab: item.dialog.opened || 0, answers: [], step: 0 });
  return held.get(item.id);
}

function head(title, tag) {
  return h("div.ask-head", {}, tag ? h("span.q-tag", {}, tag) : null, title ? h("h2", {}, title) : null);
}

function body(lines) {
  const shown = (lines || []).filter((line) => line !== undefined);
  return shown.length ? h("pre.dialog-body", {}, shown.join("\n")) : null;
}

function actions(send, extra) {
  return h("div.ask-actions", {}, h("button.btn.ghost", { onclick: () => send({ closed: true }) }, t("Close"), h("kbd", {}, t("Esc"))), extra || null);
}

function list(choices, send, kept, valueOf = (index) => index, turns) {
  const filtered = choices.map((label, index) => ({ label: String(label), index })).filter((each) => each.label.toLowerCase().includes(kept.filter.toLowerCase()));
  const tabular = choices.filter((label) => COLUMNS.test(label)).length > 1;
  const filter =
    choices.length > 8
      ? h("input.dialog-filter", {
          value: kept.filter,
          placeholder: t("Filter..."),
          "aria-label": t("Filter the choices"),
          oninput: (event) => {
            kept.filter = event.target.value;
            kept.repaint?.();
            requestAnimationFrame(() => document.querySelector(".dialog-filter")?.focus());
          },
          onkeydown: (event) => {
            if (event.key === "Enter") document.querySelector(".dialog .choice.hot")?.click();
          },
        })
      : null;
  return [
    filter,
    h(
      "div.choices.dialog-choices",
      { role: "listbox" },
      filtered.map((each, at) =>
        h(
          "div.choice-row",
          {},
          h(
            `button.choice${at === 0 ? ".hot" : ""}`,
            { role: "option", onclick: () => send({ value: valueOf(each.index) }) },
            h("span.num", {}, at < 9 ? at + 1 : "·"),
            h("span.choice-text", {}, h(tabular && COLUMNS.test(each.label) ? "span.columns" : "span", {}, each.label)),
          ),
          turns?.[each.index]
            ? h(
                "span.turns",
                {},
                h("button.icon-btn", { title: t("Previous value"), "aria-label": t("Previous value of {}", each.label), onclick: () => send({ value: { index: each.index, delta: -1 } }) }, "‹"),
                h("button.icon-btn", { title: t("Next value"), "aria-label": t("Next value of {}", each.label), onclick: () => send({ value: { index: each.index, delta: 1 } }) }, "›"),
              )
            : null,
        ),
      ),
      filtered.length ? null : h("div.none", {}, t("No matches")),
    ),
  ];
}

function typed(dialog, send, kept) {
  const input = h(dialog.kind === "edit" ? "textarea.dialog-edit" : "input.dialog-input", {
    type: dialog.kind === "secret" ? "password" : "text",
    value: dialog.kind === "edit" ? undefined : kept.text,
    autocomplete: "off",
    spellcheck: "false",
    "aria-label": dialog.title || t("Answer"),
    oninput: (event) => (kept.text = event.target.value),
    onkeydown: (event) => {
      if (event.key === "Enter" && dialog.kind !== "edit") send({ value: kept.text });
      if (event.key === "Enter" && dialog.kind === "edit" && (event.metaKey || event.ctrlKey)) send({ value: kept.text });
    },
  });
  if (dialog.kind === "edit") {
    if (!kept.loaded) {
      kept.text = String(dialog.content ?? "");
      kept.loaded = true;
    }
    input.value = kept.text;
  }
  requestAnimationFrame(() => (document.activeElement?.closest?.(".dialog") ? null : input.focus()));
  return [input, actions(send, h("button.btn.primary", { onclick: () => send({ value: kept.text }) }, dialog.kind === "edit" ? t("Save") : t("Send"), dialog.kind === "edit" ? null : h("kbd", {}, "↵")))];
}

function shown(steps, answers, index) {
  const needs = steps[index].needs;
  if (!needs) return true;
  const [at, value] = needs;
  return shown(steps, answers, at) && answers[at] === value;
}

function form(dialog, send, kept) {
  const steps = dialog.steps || [];
  const rows = steps.map((step, index) => {
    if (!shown(steps, kept.answers, index)) return null;
    const value = kept.answers[index] ?? "";
    const field = step.choices?.length
      ? h(
          "div.dialog-seg",
          { role: "radiogroup", "aria-label": step.header || step.title },
          step.choices.map((choice, at) =>
            h(
              `button${value === choice ? ".on" : ""}`,
              {
                role: "radio",
                "aria-checked": String(value === choice),
                onclick: () => {
                  kept.answers[index] = choice;
                  kept.repaint?.();
                },
              },
              step.shown?.[at] ?? choice,
            ),
          ),
        )
      : h("input.dialog-input", {
          type: step.secret ? "password" : "text",
          value,
          autocomplete: "off",
          spellcheck: "false",
          placeholder: step.optional ? t("Optional") : "",
          "aria-label": step.header || step.title,
          oninput: (event) => (kept.answers[index] = event.target.value),
        });
    return h("label.dialog-step", {}, h("span.dialog-label", {}, step.header || ""), step.title ? h("span.dialog-about", {}, step.title) : null, field);
  });
  const submit = () => send({ value: { done: steps.map((_step, index) => (shown(steps, kept.answers, index) ? kept.answers[index] ?? "" : "")) } });
  return [
    h("div.dialog-form", {}, rows),
    h(
      "div.ask-actions",
      {},
      dialog.back ? h("button.btn.ghost.ask-back", { onclick: () => send({ value: "back" }) }, t("Back")) : null,
      h("button.btn.ghost", { onclick: () => send({ closed: true }) }, t("Cancel"), h("kbd", {}, t("Esc"))),
      h("button.btn.primary", { onclick: submit }, dialog.submit || t("Done|button")),
    ),
  ];
}

function tabs(dialog, send, kept) {
  const all = dialog.tabs || [];
  const at = Math.min(kept.tab, Math.max(0, all.length - 1));
  return [
    all.length > 1
      ? h(
          "div.dialog-tabs",
          { role: "tablist" },
          all.map((tab, index) =>
            h(
              `button${index === at ? ".on" : ""}`,
              {
                role: "tab",
                "aria-selected": String(index === at),
                onclick: () => {
                  kept.tab = index;
                  kept.repaint?.();
                },
              },
              tab.title,
            ),
          ),
        )
      : null,
    h("pre.dialog-body.dialog-sheet", {}, (all[at]?.lines || []).join("\n") || " "),
    h("div.ask-actions", {}, h("button.btn.primary", { onclick: () => send({ value: true }) }, t("Close"), h("kbd", {}, t("Esc")))),
  ];
}

function slide(dialog, send) {
  const levels = dialog.levels || [];
  return [
    h(
      "div.dialog-seg",
      { role: "radiogroup", "aria-label": dialog.title },
      levels.map((level, index) => h(`button${index === dialog.selected ? ".on" : ""}`, { role: "radio", "aria-checked": String(index === dialog.selected), onclick: () => send({ value: index }) }, level)),
    ),
    actions(send),
  ];
}

function fields(dialog, send, kept) {
  return [
    h(
      "div.dialog-fields",
      {},
      (dialog.fields || []).map(([label, value]) => h("div.dialog-field", {}, h("span.dialog-label", {}, label), h("span", {}, String(value ?? "")))),
    ),
    ...list(dialog.choices || [], send, kept),
    actions(send),
  ];
}

function signing(dialog, send, kept) {
  if (!dialog.url) return [h("div.dialog-wait", {}, h("span.working-mark", {}, h("i"), h("i"), h("i")), t("Getting the link…"))];
  const safe = /^https?:\/\//.test(dialog.url) ? dialog.url : null;
  const deliver = () => kept.text.trim() && send({ value: kept.text.trim() });
  const field = h("input.dialog-input", {
    value: kept.text,
    autocomplete: "off",
    spellcheck: "false",
    "aria-label": t("Address the page ended on"),
    oninput: (event) => (kept.text = event.target.value),
    onkeydown: (event) => event.key === "Enter" && deliver(),
  });
  return [
    h("a.btn.primary.sign-link", { href: safe, target: "_blank", rel: "noreferrer" }, t("Open the sign-in page"), icon("external")),
    dialog.code ? h("p.sign-code", {}, t("Code"), h("code", {}, dialog.code)) : null,
    dialog.code
      ? null
      : h("details.sign-paste", { open: Boolean(dialog.problem) }, h("summary", {}, t("The page did not load at the end?")), h("p", {}, t("Copy its address and paste it here.")), h("div.row", {}, field, h("button.btn", { onclick: deliver }, t("Send")))),
    dialog.problem ? h("p.sign-problem", { role: "alert" }, dialog.problem) : null,
  ].filter(Boolean);
}

export function dialogCard(item, send) {
  const dialog = item.dialog || {};
  const drawn = built.get(item.id);
  if (drawn && drawn.dataset.url === String(dialog.url ?? "")) return drawn;
  const kept = keep(item);
  const node = h("div.ask.dialog", { "data-dialog": String(item.asked), "data-url": String(dialog.url ?? "") });
  built.set(item.id, node);
  const done = (reply) => {
    held.delete(item.id);
    built.delete(item.id);
    send(reply);
  };
  const paint = () => {
    const parts = [];
    switch (dialog.kind) {
      case "choose":
      case "watch":
      case "offer":
        parts.push(head(dialog.title), body(dialog.body), ...list(dialog.choices || [], done, kept), actions(done));
        break;
      case "code":
        parts.push(head(dialog.title || t("Code")), h("pre.dialog-body.dialog-code", {}, String(dialog.code ?? "")), ...list(dialog.choices || [], done, kept), actions(done));
        break;
      case "pick":
        parts.push(head(dialog.title), ...list(dialog.choices || [], done, kept), actions(done));
        break;
      case "turn":
        parts.push(head(dialog.title), ...list(dialog.choices || [], done, kept, (index) => ({ index, delta: 0 }), dialog.turns), actions(done));
        break;
      case "text":
      case "secret":
      case "edit":
        parts.push(head(dialog.title || dialog.path, dialog.kind === "edit" ? t("Edit") : null), ...typed(dialog, done, kept));
        break;
      case "form":
        parts.push(head(dialog.title), ...form(dialog, done, kept));
        break;
      case "tabs":
        parts.push(...tabs(dialog, done, kept));
        break;
      case "slide":
        parts.push(head(dialog.title), ...slide(dialog, done));
        break;
      case "fields":
        parts.push(head(dialog.title), ...fields(dialog, done, kept));
        break;
      case "signing":
        parts.push(head(dialog.title || t("Signing in")), ...signing(dialog, done, kept), actions(done));
        break;
      default:
        parts.push(head(dialog.title || t("The agent asks")), body(dialog.body), actions(done));
    }
    node.replaceChildren(...parts.filter(Boolean));
  };
  kept.repaint = paint;
  paint();
  return node;
}

export function forgetDialogs() {
  built.clear();
}

export function closeDialog(item, send) {
  held.delete(item.id);
  built.delete(item.id);
  send({ closed: true });
}

function moveHot(event) {
  const choices = [...document.querySelectorAll(".dialog .dialog-choices .choice")];
  if (!choices.length) return false;
  const at = choices.findIndex((each) => each.classList.contains("hot"));
  if (event.key === "Enter") {
    if (at < 0 || event.target.closest?.("textarea, input, button")) return false;
    event.preventDefault();
    choices[at].click();
    return true;
  }
  const next = at < 0 ? (event.key === "ArrowDown" ? 0 : choices.length - 1) : (at + (event.key === "ArrowDown" ? 1 : -1) + choices.length) % choices.length;
  event.preventDefault();
  choices.forEach((each, index) => each.classList.toggle("hot", index === next));
  choices[next].scrollIntoView({ block: "nearest" });
  return true;
}

export function pickByKey(event) {
  if (["ArrowDown", "ArrowUp", "Enter"].includes(event.key) && !event.target.closest?.("textarea")) return moveHot(event);
  if (!/^[1-9]$/.test(event.key) || event.target.closest?.("textarea, input")) return false;
  const choices = document.querySelectorAll(".dialog .dialog-choices .choice");
  const chosen = choices[Number(event.key) - 1];
  if (!chosen) return false;
  event.preventDefault();
  chosen.click();
  return true;
}

export function pendingDialog(card) {
  return card?.items?.find((item) => item.kind === "dialog" && item.status === "pending") || null;
}

export function consoleOutput(item) {
  return h(`div.console-out${item.tone === "notice" ? ".notice-out" : ""}`, {}, item.text);
}

export { icon };
