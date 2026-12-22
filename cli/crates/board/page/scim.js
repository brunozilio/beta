import { h, icon, replace } from "./dom.js";
import { keptAs } from "./idp.js";
import { toggle } from "./permissions.js";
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
    const copy = h("button.icon-btn", { type: "button", "aria-label": t("Copy {}", t("Token")), "data-tip": t("Copy"), onclick: () => navigator.clipboard?.writeText(token).catch(() => {}) }, icon("copy"));
    return h("div.idp-row", {}, h("span", {}, t("Shown only now")), h("code", {}, token), copy);
  }

  function endpoint(place) {
    const copy = () => navigator.clipboard?.writeText(place).catch(() => {});
    return h("div.idp-row", {}, h("span", {}, t("Endpoint")), h("code", {}, place), h("button.icon-btn", { type: "button", "aria-label": t("Copy {}", t("Endpoint")), "data-tip": t("Copy"), "data-side": "top", onclick: copy }, icon("copy")));
  }

  function tokenLine() {
    const state = keptAs(told.directory.tokenFrom, told.directory.tokenName) || t("Missing");
    const actions = asking
      ? [h("button.btn.ghost", { type: "button", onclick: () => ((asking = false), paint()) }, t("Cancel")), h("button.btn.sure", { type: "button", disabled: busy, onclick: rotate }, t("Rotate token"))]
      : h("button.btn", { type: "button", disabled: busy, onclick: () => ((asking = true), paint()) }, t("Rotate"));
    return h("div.idp-row", {}, h("span.set-two", {}, t("Token"), h("small", {}, asking ? t("The current token stops working") : state)), actions);
  }

  function paint() {
    if (!told) return;
    const on = told.directory.on;
    const place = told.places?.scim;
    const line = { id: "directory", name: t("Only people in the directory may sign in"), note: on && !place ? t("No server address") : "", on, busy };
    replace(node, h("h2.set-part", {}, t("Directory (SCIM)")), h("ul.set-list", {}, toggle(line, turn)), on ? h("div.idp-box", {}, place ? endpoint(place) : null, tokenLine(), token ? shown() : null) : null);
  }

  function update(next) {
    told = next;
    if (!told?.directory?.on) token = "";
    paint();
  }

  return { update };
}
