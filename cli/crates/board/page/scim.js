import { h, icon, replace } from "./dom.js";
import { keptAs } from "./idp.js";
import { t } from "./words.js";

export function mountScim(node, { ask, took }) {
  let told = null;
  let token = "";
  let asking = false;
  let busy = false;

  async function turn(on) {
    busy = true;
    paint();
    const next = await ask("PUT", "/api/company", { directory: on });
    busy = false;
    asking = false;
    token = next?.token || "";
    if (next) took(next);
    update(next || told);
  }

  async function rotate() {
    busy = true;
    paint();
    const next = await ask("POST", "/api/company/token");
    busy = false;
    asking = false;
    token = next?.token || "";
    if (next) took(next);
    update(next || told);
  }

  function shown() {
    const copy = h("button.btn", { type: "button", onclick: () => navigator.clipboard?.writeText(token).catch(() => {}) }, icon("copy"), t("Copy"));
    return h("li.set-item.idp-token", {}, h("p.us-note", {}, t("Shown only now. Paste it in your identity provider.")), h("div.us-key", {}, h("code", {}, token), copy));
  }

  function endpoint(place) {
    const copy = () => navigator.clipboard?.writeText(place).catch(() => {});
    const named = h("span.set-two", {}, h("span.set-name", {}, t("Endpoint")), h("span.set-sub.mono", {}, place));
    const button = h("button.icon-btn", { type: "button", "aria-label": t("Copy {}", t("Endpoint")), "data-tip": t("Copy"), "data-side": "top", onclick: copy }, icon("copy"));
    return h("li.set-item", {}, h("div.set-line", {}, h("span.set-tile", {}, icon("globe")), named, button));
  }

  function tokenLine() {
    const state = keptAs(told.directory.tokenFrom, told.directory.tokenName) || t("Missing");
    const actions = asking
      ? [h("button.btn.ghost", { type: "button", onclick: () => ((asking = false), paint()) }, t("Cancel")), h("button.btn.sure", { type: "button", disabled: busy, onclick: rotate }, t("Rotate token"))]
      : [h("button.btn", { type: "button", disabled: busy, onclick: () => ((asking = true), paint()) }, t("Rotate"))];
    const named = h("span.set-two", {}, h("span.set-name", {}, t("Token")), h("span.set-sub", {}, asking ? t("The current token stops working") : state));
    return h("li.set-item", {}, h("div.set-line", {}, h("span.set-tile", {}, icon("selection")), named, ...actions));
  }

  function paint() {
    if (!told) return;
    const on = told.directory.on;
    const place = told.places?.scim;
    const sub = on ? (place ? "" : t("Set the server's address to reach it")) : t("Off");
    const toggle = h("input", { type: "checkbox", role: "switch", checked: on, disabled: busy, "aria-label": t("Directory (SCIM)"), onchange: (event) => turn(event.target.checked) });
    const named = h("span.set-two", {}, h("span.set-name", {}, t("Only people in the directory may sign in")), sub ? h("span.set-sub", {}, sub) : null);
    const rows = [h("li.set-item", {}, h("label.set-line.set-toggle", {}, h("span.set-tile", {}, icon("team")), named, toggle))];
    if (on && place) rows.push(endpoint(place));
    if (on) rows.push(tokenLine());
    if (on && token) rows.push(shown());
    replace(node, h("section.set-section", {}, h("div.set-head", {}, h("h2", {}, t("Directory (SCIM)"))), h("ul.set-list", {}, rows)));
  }

  function update(next) {
    told = next;
    if (!told?.directory?.on) token = "";
    paint();
  }

  return { update };
}
