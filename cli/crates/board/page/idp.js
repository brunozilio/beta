import { brand } from "./brand.js";
import { h, icon, replace } from "./dom.js";
import { openMenu } from "./menu.js";
import { mountScim } from "./scim.js";
import { ROLES, roleName } from "./people.js";
import { broken, pageHead, radios, savedMark, waitingLines } from "./setkit.js";
import { t } from "./words.js";

export const KINDS = ["none", "oidc", "saml"];
const FIELDS = { oidc: ["issuer", "client", "groups", "scopes"], saml: ["metadata", "entity", "groups"], none: [] };

export function kindName(kind) {
  return { none: t("Password or passkey"), oidc: t("Company account"), saml: "SAML" }[kind];
}

function kindNote(kind) {
  return { none: t("You add each person"), oidc: "OpenID Connect", saml: t("Your own provider") }[kind];
}

export function draftOf(told) {
  const texts = Object.fromEntries(["issuer", "client", "groups", "scopes", "metadata", "entity"].map((name) => [name, told[name] || ""]));
  const roles = (told.roles || []).map((row) => ({ group: row.group, role: row.role }));
  return { kind: told.kind, ...texts, roles, everyone: told.everyone || "", hours: told.hours ? String(told.hours) : "", secret: undefined };
}

export function bodyOf(draft) {
  const body = { kind: draft.kind };
  if (draft.kind === "none") return body;
  for (const name of FIELDS[draft.kind]) body[name] = draft[name].trim();
  if (draft.kind === "oidc" && draft.secret !== undefined) body.secret = draft.secret;
  body.roles = draft.roles.filter((row) => row.group.trim()).map((row) => ({ group: row.group.trim(), role: row.role }));
  body.everyone = draft.everyone;
  body.hours = draft.hours.trim() ? Number(draft.hours) : null;
  return body;
}

export function changed(draft, told) {
  return JSON.stringify(bodyOf(draft)) !== JSON.stringify(bodyOf(draftOf(told)));
}

export function placesOf(told, kind) {
  const at = told.places;
  if (!at || kind === "none") return [];
  if (kind === "oidc") return [{ name: t("Redirect URI"), value: at.back }];
  return [
    { name: t("Reply URL (ACS)"), value: at.saml },
    { name: t("Entity ID and metadata"), value: at.metadata },
  ];
}

export function keptAs(from, name) {
  if (from === "kept") return t("Kept on the server");
  if (from === "variable") return t("Set by {}", name);
  return "";
}

function row(name, ...body) {
  return h("label.idp-row", {}, h("span", {}, name), body);
}

function copyRow(name, value) {
  const copy = () => navigator.clipboard?.writeText(value).catch(() => {});
  return h("div.idp-row", {}, h("span", {}, name), h("code", {}, value), h("button.icon-btn", { type: "button", "aria-label": t("Copy {}", name), "data-tip": t("Copy"), "data-side": "top", onclick: copy }, icon("copy")));
}

function picker(label, shown, items) {
  const open = (at) => openMenu({ anchor: at, label, side: "bottom-end", groups: [{ items }] });
  return h("button.select", { type: "button", "aria-haspopup": "listbox", "aria-label": `${label}: ${shown}`, onclick: (event) => open(event.currentTarget) }, shown);
}

const PLACEHOLDERS = {
  issuer: () => "https://login.example.com",
  url: () => "https://tasks.example.com",
  client: () => "",
  scopes: () => "openid profile email",
  groups: () => "groups",
  metadata: () => t("https:// address or file path"),
  entity: () => t("Optional"),
};

const LABELS = {
  issuer: () => t("Issuer"),
  client: () => t("Client ID"),
  scopes: () => t("Scopes"),
  groups: () => t("Groups claim"),
  metadata: () => t("Metadata"),
  entity: () => t("Entity ID"),
};

let left = null;

export function mountIdp(box, ctx) {
  let told = null;
  let draft = null;
  let busy = false;
  let checked = null;
  let problem = "";
  const saved = savedMark();
  const badge = h("span.idp-restart", { hidden: true }, t("Restart to apply"));
  const root = h("div.idp", {}, waitingLines(4));
  const scim = h("div");
  const keyed = h("div");

  function field(name) {
    const input = h("input.input", { value: draft[name], placeholder: PLACEHOLDERS[name](), spellcheck: "false", autocomplete: "off", oninput: (event) => ((draft[name] = event.target.value), settle()) });
    return row(name === "groups" && draft.kind === "saml" ? t("Groups attribute") : LABELS[name](), input);
  }

  function secret() {
    const state = keptAs(told.secretFrom, told.secretName);
    const removing = draft.secret === null;
    const input = h("input.input", { type: "password", value: typeof draft.secret === "string" ? draft.secret : "", disabled: removing, placeholder: removing ? t("Removed on save") : state || t("None"), autocomplete: "new-password", oninput: (event) => ((draft.secret = event.target.value || undefined), settle()) });
    const undo = () => ((draft.secret = undefined), paint());
    const forget = () => ((draft.secret = null), paint());
    const side = removing ? h("button.btn.ghost", { type: "button", onclick: undo }, t("Undo")) : state && told.secretFrom === "kept" ? h("button.btn.ghost", { type: "button", onclick: forget }, t("Remove")) : null;
    return row(t("Client secret"), input, side);
  }

  function kinds() {
    const options = KINDS.map((id) => ({ id, name: kindName(id) }));
    return radios("div.idp-kinds", { label: t("How people sign in"), options, on: draft.kind, choose }, (each) => [h("i"), h("strong", {}, each.name), h("small", {}, kindNote(each.id))]);
  }

  function choose(kind) {
    draft.kind = kind;
    checked = null;
    problem = "";
    paint();
    root.querySelector(".idp-kinds .on")?.focus({ preventScroll: true });
  }

  function roleRow(each) {
    const group = h("input.input", { value: each.group, placeholder: t("Group"), "aria-label": t("Group"), spellcheck: "false", oninput: (event) => ((each.group = event.target.value), settle()) });
    const items = ROLES.map((role) => ({ label: roleName(role), on: role === each.role, run: () => ((each.role = role), paint()) }));
    const drop = () => ((draft.roles = draft.roles.filter((one) => one !== each)), paint());
    return h("div.idp-row.idp-role", {}, group, picker(t("Role of {}", each.group || t("Group")), roleName(each.role), items), h("button.icon-btn", { type: "button", "aria-label": `${t("Remove")} ${each.group}`, "data-tip": t("Remove"), "data-side": "top", onclick: drop }, icon("x")));
  }

  function add() {
    draft.roles.push({ group: "", role: "viewer" });
    paint();
    [...root.querySelectorAll(".idp-role")].at(-1)?.querySelector("input").focus();
  }

  function roles() {
    const everyone = [{ label: t("No access"), on: !draft.everyone, run: () => ((draft.everyone = ""), paint()) }, ...ROLES.map((role) => ({ label: roleName(role), on: role === draft.everyone, run: () => ((draft.everyone = role), paint()) }))];
    const hours = h("input.input.idp-hours", { type: "number", min: "1", max: "24", step: "1", value: draft.hours, placeholder: "8", oninput: (event) => ((draft.hours = event.target.value), settle()) });
    return [
      h("h2.set-part", {}, t("Roles by group")),
      h("div.idp-box", {}, draft.roles.map(roleRow), h("div.idp-row", {}, h("span", {}, t("Everyone else")), picker(t("Everyone else"), draft.everyone ? roleName(draft.everyone) : t("No access"), everyone)), h("div.idp-row", {}, h("button.btn.ghost", { type: "button", onclick: add }, icon("plus"), t("Add group")))),
      h("div.idp-box", {}, row(t("Hours a sign-in lasts"), hours)),
    ];
  }

  function places() {
    if (!told.url) return address();
    return [h("h2.set-part", {}, t("For your identity provider")), h("div.idp-box", {}, placesOf(told, draft.kind).map((each) => copyRow(each.name, each.value)))];
  }

  function address() {
    const input = h("input.input", { type: "url", placeholder: PLACEHOLDERS.url(), "aria-label": t("Address people open"), autocomplete: "off", spellcheck: "false" });
    const said = h("p.set-problem", { role: "alert", hidden: true });
    const keep = async (event) => {
      event.preventDefault();
      if (!input.value.trim()) return input.focus();
      const next = await ctx.api("PUT", "/api/company", { url: input.value.trim() }).then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
      if (next.problem) return (said.hidden = false), (said.textContent = next.problem), input.focus();
      took(next.value, true);
      saved.say();
    };
    return [h("h2.set-part", {}, t("Address people open")), h("form.idp-box", { onsubmit: keep }, h("div.idp-row", {}, input, h("button.btn", { type: "submit" }, t("Save")))), said];
  }

  function foot() {
    const dirty = changed(draft, told);
    const none = draft.kind === "none";
    const button = (label, look, onclick) => h(`button.btn${look}`, { type: "button", disabled: busy, onclick }, label);
    const failed = checked && !checked.ok;
    const main = !dirty ? null : none ? button(t("Turn off company sign-in"), ".solid", save) : button(failed ? t("Save anyway") : t("Test and save"), failed ? "" : ".solid", failed ? save : tested);
    const test = none || (dirty && !failed) ? null : button(t("Test sign-in"), "", tryIt);
    const result = checked ? h(`span.idp-result${checked.ok ? ".pass" : ".bad"}`, { role: "status" }, checked.ok ? icon("check") : null, checked.text) : null;
    return h("div.idp-foot", {}, main, test, dirty ? button(t("Discard"), ".ghost", discard) : null, result);
  }

  function form() {
    if (draft.kind === "none") return null;
    const fields = FIELDS[draft.kind].map(field);
    if (draft.kind === "oidc") fields.splice(2, 0, secret());
    return [h("div.idp-box", {}, fields), roles(), places()];
  }

  function paint() {
    badge.hidden = !told.restart;
    replace(root, kinds(), form(), problem ? h("p.set-problem", { role: "alert" }, problem) : null, foot());
    scim.hidden = draft.kind === "none" && !told.directory?.on;
    keyed.hidden = draft.kind !== "none";
  }

  function settle() {
    checked = null;
    root.querySelector(".idp-foot")?.replaceWith(foot());
  }

  function took(next, keep = false) {
    told = next;
    if (!keep) draft = draftOf(told);
    paint();
  }

  function discard() {
    draft = draftOf(told);
    problem = "";
    checked = null;
    paint();
  }

  async function asking(work) {
    busy = true;
    problem = "";
    settle();
    try {
      return { value: await work() };
    } catch (error) {
      return { problem: error.message || String(error) };
    } finally {
      busy = false;
    }
  }

  async function save() {
    const next = await asking(() => ctx.api("PUT", "/api/company", bodyOf(draft)));
    if (next.value) {
      took(next.value);
      directory.update(next.value);
      return saved.say();
    }
    problem = next.problem;
    paint();
  }

  async function tryIt() {
    const reached = await asking(() => ctx.api("POST", "/api/company/test", bodyOf(draft)));
    checked = reached.value ? { ok: true, text: t("Reached {}", reached.value.reached) } : { ok: false, text: reached.problem };
    paint();
    return checked.ok;
  }

  async function tested() {
    if (await tryIt()) save();
  }

  async function countKeys() {
    const found = await ctx.api("GET", "/api/people").catch(() => null);
    const own = (found?.people || []).filter((each) => each.from === "people" && each.active);
    if (own.length) replace(keyed, h("div.idp-box", {}, h("div.idp-row", {}, h("span", {}, t("People with a passkey")), h("span.set-who", {}, t("{} of {}", own.filter((each) => each.passkeys).length, own.length)))));
  }

  const directory = mountScim(scim, { ask: ctx.ask, took: (next) => took(next, true) });

  async function load() {
    const next = await ctx.api("GET", "/api/company").then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (next.problem) return replace(root, broken(next.problem, load));
    took(next.value);
    if (left) draft = { ...draft, ...left };
    left = null;
    paint();
    directory.update(next.value);
  }

  replace(box, pageHead(t("Sign-in|page"), ctx.back, badge, saved.element), root, keyed, scim);
  load();
  countKeys();
  return { destroy: () => (left = draft && changed(draft, told) ? draft : null) };
}
