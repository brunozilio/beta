import { api, state, toast } from "./app.js";
import { h, replace } from "./dom.js";
import { t } from "./words.js";

export function passwordField() {
  const element = h("div.pw");
  const field = (label, autocomplete) => h("input.input", { type: "password", placeholder: label, "aria-label": label, autocomplete, spellcheck: "false", maxlength: 256 });
  let problem = "";
  let busy = false;

  function shut() {
    problem = "";
    replace(element, h("button.btn", { type: "button", onclick: open }, t("Change password")));
  }

  function open() {
    const current = field(t("Current password"), "current-password");
    const next = field(t("New password, 10 characters or more"), "new-password");
    const said = h("p.set-problem", { role: "alert", hidden: true });
    const save = async (event) => {
      event.preventDefault();
      if (busy || !current.value || !next.value) return;
      busy = true;
      problem = "";
      const told = await api("POST", "/api/me/password", { current: current.value, password: next.value }).catch((error) => ((problem = error.message || String(error)), null));
      busy = false;
      if (!told) return (said.hidden = false), (said.textContent = problem), current.select();
      toast(t("Password changed; other devices signed out"));
      shut();
      element.querySelector("button").focus({ preventScroll: true });
    };
    const who = h("input.us-file", { name: "username", autocomplete: "username", value: state.person, tabindex: "-1", "aria-hidden": "true", readonly: true });
    replace(element, h("form.pw-form", { onsubmit: save }, who, current, next, said, h("div.set-doing", {}, h("button.btn.solid", { type: "submit" }, t("Change password")), h("button.btn.ghost", { type: "button", onclick: shut }, t("Cancel")))));
    current.focus({ preventScroll: true });
  }

  shut();
  return element;
}
