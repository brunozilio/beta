import { api, attempt, state } from "./app.js";
import { h } from "./dom.js";
import { t } from "./words.js";

async function answer(item, body) {
  const told = await attempt(() => api("PUT", "/api/tools", { id: item.tool.id, ...body }));
  if (told) state.allowed = { ...state.allowed, asks: told.asks };
  return told;
}

export function toolView(item, held) {
  const kept = (held.tool ||= { reads: true, changes: true });
  const turn = (name, on) => {
    kept[name] = on;
    if (name === "reads" && !on) kept.changes = false;
    if (name === "changes" && on) kept.reads = true;
    held.repaint();
  };
  const toggle = (name, label) => h("label.set-toggle.in-access", {}, label, h("input", { type: "checkbox", role: "switch", checked: kept[name], disabled: held.sending, onchange: (event) => turn(name, event.target.checked) }));
  const decide = (act) => held.settle(() => answer(item, { act, changes: kept.changes }), act);
  return [
    h("div.in-accesses", {}, toggle("reads", t("Read|access")), toggle("changes", t("Create and edit"))),
    h(
      "div.actions.in-actions",
      {},
      h("button.btn.primary", { type: "button", "data-act": "approve", disabled: held.sending || !kept.reads, onclick: () => decide("approve") }, t("Approve")),
      h("button.btn", { type: "button", "data-act": "deny", disabled: held.sending, onclick: () => decide("deny") }, t("Refuse")),
    ),
  ];
}
