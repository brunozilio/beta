import { h, icon } from "./dom.js";

const held = new Map();
const built = new Map();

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
  return h("div.ask-actions", {}, h("span.ask-esc", {}, "Esc to close"), extra || null, h("button.btn", { onclick: () => send({ closed: true }) }, "Close"));
}

function list(choices, send, kept, valueOf = (index) => index, turns) {
  const filtered = choices.map((label, index) => ({ label: String(label), index })).filter((each) => each.label.toLowerCase().includes(kept.filter.toLowerCase()));
  const filter =
    choices.length > 8
      ? h("input.dialog-filter", {
          value: kept.filter,
          placeholder: "Filter...",
          "aria-label": "Filter the choices",
          oninput: (event) => {
            kept.filter = event.target.value;
            kept.repaint?.();
            requestAnimationFrame(() => document.querySelector(".dialog-filter")?.focus());
          },
          onkeydown: (event) => {
            if (event.key === "Enter" && filtered[0]) send({ value: valueOf(filtered[0].index) });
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
            "button.choice",
            { role: "option", onclick: () => send({ value: valueOf(each.index) }) },
            h("span.num", {}, at < 9 ? at + 1 : "·"),
            h("span.choice-text", {}, h(/\S\s{2,}\S/.test(each.label) ? "span.columns" : "span", {}, each.label)),
          ),
          turns?.[each.index]
            ? h(
                "span.turns",
                {},
                h("button.icon-btn", { title: "Previous value", "aria-label": `Previous value of ${each.label}`, onclick: () => send({ value: { index: each.index, delta: -1 } }) }, "‹"),
                h("button.icon-btn", { title: "Next value", "aria-label": `Next value of ${each.label}`, onclick: () => send({ value: { index: each.index, delta: 1 } }) }, "›"),
              )
            : null,
        ),
      ),
      filtered.length ? null : h("div.none", {}, "Nothing matches."),
    ),
  ];
}

function typed(dialog, send, kept) {
  const input = h(dialog.kind === "edit" ? "textarea.dialog-edit" : "input.dialog-input", {
    type: dialog.kind === "secret" ? "password" : "text",
    value: dialog.kind === "edit" ? undefined : kept.text,
    autocomplete: "off",
    spellcheck: "false",
    "aria-label": dialog.title || "Answer",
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
  return [input, actions(send, h("button.btn.primary", { onclick: () => send({ value: kept.text }) }, dialog.kind === "edit" ? "Save" : "Send"))];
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
          step.choices.map((choice) =>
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
              choice,
            ),
          ),
        )
      : h("input.dialog-input", {
          type: step.secret ? "password" : "text",
          value,
          autocomplete: "off",
          spellcheck: "false",
          placeholder: step.optional ? "Optional" : "",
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
      h("span.ask-esc", {}, "Esc to close"),
      dialog.back ? h("button.btn", { onclick: () => send({ value: "back" }) }, "Back") : null,
      h("button.btn", { onclick: () => send({ closed: true }) }, "Cancel"),
      h("button.btn.primary", { onclick: submit }, dialog.submit || "Done"),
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
    h("div.ask-actions", {}, h("span.ask-esc", {}, "Esc to close"), h("button.btn.primary", { onclick: () => send({ value: true }) }, "Close")),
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

export function dialogCard(item, send) {
  const dialog = item.dialog || {};
  if (built.has(item.id)) return built.get(item.id);
  const kept = keep(item);
  const node = h("div.ask.dialog", { "data-dialog": String(item.asked) });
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
        parts.push(head(dialog.title || "Code"), h("pre.dialog-body.dialog-code", {}, String(dialog.code ?? "")), ...list(dialog.choices || [], done, kept), actions(done));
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
        parts.push(head(dialog.title || dialog.path, dialog.kind === "edit" ? "Edit" : null), ...typed(dialog, done, kept));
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
        parts.push(head(dialog.title || "Signing in"), h("div.dialog-wait", {}, h("span.working-mark", {}, h("i"), h("i"), h("i")), "Finish signing in in the browser that opened."), actions(done));
        break;
      default:
        parts.push(head(dialog.title || "The agent asks"), body(dialog.body), actions(done));
    }
    node.replaceChildren(...parts.filter(Boolean));
  };
  kept.repaint = paint;
  paint();
  return node;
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
    if (at < 0 || event.target.closest?.("textarea, input")) return false;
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

export function dialogLine(item) {
  const dialog = item.dialog || {};
  const title = dialog.title || dialog.path || (dialog.kind === "tabs" ? (dialog.tabs || []).map((tab) => tab.title).join(" · ") : dialog.steps?.[0]?.header || "Dialog");
  const verb = item.status === "closed" ? "Closed" : dialog.kind === "tabs" ? "Viewed" : ["form", "text", "secret", "edit"].includes(dialog.kind) ? "Filled" : "Chose";
  return [h("span.verb", {}, verb), h("span.what", {}, item.status === "answered" && item.answer && item.answer !== "Done" ? `${title} · ${item.answer}` : title)];
}

export { icon };
