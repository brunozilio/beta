import { added, device, missing, removed } from "/own/passkey.js";
import { h, icon, replace } from "./dom.js";
import { state, toast } from "./app.js";
import { passkeyMark } from "./logos.js";
import { language, t } from "./words.js";

function day(moment) {
  return new Intl.DateTimeFormat(language(), { day: "numeric", month: "short" }).format(new Date(moment));
}

export function whenOf(passkey) {
  return passkey.used ? t("Added {} · Last used {}", day(passkey.added), day(passkey.used)) : t("Added {} · Never used", day(passkey.added));
}

function onEnter(work) {
  return (event) => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    work();
  };
}

function secret(label) {
  return h("input.input.us-secret", { type: "password", placeholder: label, "aria-label": label, autocomplete: "current-password", spellcheck: "false" });
}

export function passkeysField(load) {
  const element = h("div.us-passkeys", {}, h("p.set-quiet", {}, t("Loading…")));
  let me = null;
  let held = [];
  let removing = "";
  let adding = false;
  let busy = false;
  let problem = "";

  function line(...children) {
    return h("div.set-line", {}, passkeyMark(), ...children);
  }

  function begin() {
    adding = true;
    removing = "";
    problem = "";
    if (me) paint();
  }

  function failed() {
    return problem ? h("p.set-problem", { role: "alert" }, problem) : null;
  }

  function close() {
    removing = "";
    adding = false;
    problem = "";
    paint();
  }

  async function run(work, done) {
    if (busy) return;
    busy = true;
    problem = "";
    paint();
    const why = await work();
    busy = false;
    if (why) {
      problem = why;
      paint();
      element.querySelector(".us-secret")?.select();
      return;
    }
    removing = "";
    adding = false;
    toast(done);
    load();
  }

  function removeRow(passkey) {
    const password = secret(t("Your password"));
    const go = () => password.value && run(() => removed(me, password.value, passkey.id), t("Passkey removed"));
    const row = h(
      "li.set-item.us-asking",
      { onkeydown: onEnter(go) },
      line(h("span.set-two", {}, h("strong", {}, passkey.name)), password, h("button.btn.sure", { type: "button", disabled: busy, onclick: go }, t("Remove")), h("button.icon-btn", { type: "button", "aria-label": t("Cancel"), "data-tip": t("Cancel"), onclick: close }, icon("x"))),
      failed(),
    );
    requestAnimationFrame(() => !busy && password.focus({ preventScroll: true }));
    return row;
  }

  function keptRow(passkey) {
    if (removing === passkey.id) return removeRow(passkey);
    const remove = h("button.btn.ghost", { type: "button", "aria-label": `${t("Remove")} ${passkey.name}`, onclick: () => ((removing = passkey.id), (adding = false), (problem = ""), paint()) }, t("Remove"));
    return h("li.set-item", {}, line(h("span.set-two", {}, h("strong", {}, passkey.name), h("small", {}, whenOf(passkey))), remove));
  }

  function addRow() {
    const name = h("input.input.us-key-name", { value: device(), maxlength: 64, autocomplete: "off", "aria-label": t("Name of the passkey") });
    const password = secret(t("Your password"));
    const go = () => password.value && run(() => added(me, password.value, name.value.trim() || device()), t("Passkey added"));
    const row = h(
      "li.set-item.us-asking",
      { onkeydown: onEnter(go) },
      line(name, password, h("button.btn.primary", { type: "button", disabled: busy, onclick: go }, t("Add")), h("button.icon-btn", { type: "button", "aria-label": t("Cancel"), "data-tip": t("Cancel"), onclick: close }, icon("x"))),
      failed(),
    );
    requestAnimationFrame(() => !busy && password.focus({ preventScroll: true }));
    return row;
  }

  function paint() {
    const why = missing(me);
    const rows = [...held.map(keptRow), adding ? addRow() : null];
    const add = why ? h("p.set-quiet", {}, why) : adding ? null : h("button.btn", { type: "button", onclick: begin }, held.length ? t("Add a passkey") : t("Create passkey"));
    const kept = h("input.us-file", { name: "username", autocomplete: "username", value: state.person, tabindex: "-1", "aria-hidden": "true", readonly: true });
    replace(element, rows.some(Boolean) ? h("ul", {}, rows) : null, add, kept);
  }

  return {
    element,
    add: begin,
    show(account, told) {
      me = told;
      held = account.passkeys || [];
      paint();
    },
    note(told) {
      replace(element, typeof told === "string" ? h("p.set-quiet", {}, told) : told);
    },
  };
}
