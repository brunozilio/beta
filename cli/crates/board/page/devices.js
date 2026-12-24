import { api, attempt, state, toast } from "./app.js";
import { h, icon, replace } from "./dom.js";
import { agoOf } from "./figures.js";
import { broken } from "./setkit.js";
import { t } from "./words.js";

export function deviceNote(device) {
  return device.here ? t("This device") : t("Last used {}", agoOf(device.used));
}

export function devicesField() {
  const element = h("div.dv", {}, h("p.set-quiet", {}, t("Loading…")));

  async function end(each) {
    const told = await attempt(() => api("POST", "/api/leave/device", { id: each.id }));
    if (!told) return load();
    toast(t("Signed out"));
    show(told.devices);
  }

  function row(each) {
    const name = each.name?.includes(",") ? each.name.replace(", ", " · ") : t("Unknown device");
    const out = each.here ? null : h("button.btn.ghost", { type: "button", "aria-label": `${t("Sign out")}: ${name}`, onclick: () => end(each) }, t("Sign out"));
    return h("li.set-item", {}, h("div.set-line", {}, icon("monitor"), h("span.set-two", {}, h("strong", {}, name), h("small", {}, deviceNote(each))), out));
  }

  function show(devices) {
    replace(element, h("ul", {}, devices.map(row)));
  }

  async function load() {
    const told = await api("GET", "/api/me/devices").then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (told.problem) return replace(element, broken(told.problem, load));
    show(told.value.devices);
  }

  load();
  return { element, load };
}

export function passwordField(done) {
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
      done();
    };
    const who = h("input.us-file", { name: "username", autocomplete: "username", value: state.person, tabindex: "-1", "aria-hidden": "true", readonly: true });
    replace(element, h("form.pw-form", { onsubmit: save }, who, current, next, said, h("div.set-doing", {}, h("button.btn.solid", { type: "submit" }, t("Change password")), h("button.btn.ghost", { type: "button", onclick: shut }, t("Cancel")))));
    current.focus({ preventScroll: true });
  }

  shut();
  return element;
}
