import { brand } from "./brand.js";
import { h, icon, replace } from "./dom.js";
import { openMenu } from "./menu.js";
import { mountScim } from "./scim.js";
import { ROLES, roleName } from "./users.js";
import { t } from "./words.js";

export const KINDS = ["none", "oidc", "saml"];
const FIELDS = { oidc: ["issuer", "client", "groups", "scopes"], saml: ["metadata", "entity", "groups"], none: [] };

export function kindName(kind) {
  return { none: t("Off"), oidc: "OpenID Connect", saml: "SAML" }[kind];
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

function copyRow(name, value) {
  const copy = () => navigator.clipboard?.writeText(value).catch(() => {});
  return h(
    "div.idp-place",
    {},
    h("span.us-label", {}, name),
    h("input.input.mono", { readonly: true, value, "aria-label": name, onfocus: (event) => event.target.select() }),
    h("button.icon-btn", { type: "button", "aria-label": t("Copy {}", name), "data-tip": t("Copy"), "data-side": "top", onclick: copy }, icon("copy")),
  );
}

function picker(label, shown, items) {
  const open = (at) => openMenu({ anchor: at, label, side: "bottom", groups: [{ items }] });
  return h("button.select.idp-pick", { type: "button", "aria-haspopup": "listbox", "aria-label": label, onclick: (event) => open(event.currentTarget) }, shown);
}

const PLACEHOLDERS = {
  issuer: () => "https://login.example.com",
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

export function mountIdp(node) {
  let told = null;
  let draft = null;
  let busy = false;
  let checked = null;
  let problem = "";
  const root = h("div.set-sections.idp");
  const scim = h("div.idp-scim");
  node.append(root);

  async function ask(method, path, body, quiet = false) {
    const { api, attempt } = await import("./app.js");
    if (!quiet) return attempt(() => api(method, path, body));
    try {
      return await api(method, path, body);
    } catch (error) {
      problem = error.message || String(error);
      return null;
    }
  }

  function field(name) {
    const input = h("input.input", { value: draft[name], placeholder: PLACEHOLDERS[name](), spellcheck: "false", autocomplete: "off", oninput: (event) => ((draft[name] = event.target.value), settle()) });
    const label = name === "groups" && draft.kind === "saml" ? t("Groups attribute") : LABELS[name]();
    return h("label.us-field", {}, h("span.us-label", {}, label), input);
  }

  function secret() {
    const state = keptAs(told.secretFrom, told.secretName);
    const removing = draft.secret === null;
    const input = h("input.input", { type: "password", value: typeof draft.secret === "string" ? draft.secret : "", disabled: removing, placeholder: removing ? t("Removed on save") : state || t("None"), autocomplete: "new-password", oninput: (event) => ((draft.secret = event.target.value || undefined), settle()) });
    const undo = () => ((draft.secret = undefined), paint());
    const forget = () => ((draft.secret = null), paint());
    const side = removing ? h("button.btn.ghost", { type: "button", onclick: undo }, t("Undo")) : state && told.secretFrom === "kept" ? h("button.btn.ghost", { type: "button", onclick: forget }, t("Remove")) : null;
    return h("label.us-field", {}, h("span.us-label", {}, t("Client secret")), h("div.idp-secret", {}, input, side));
  }

  function kinds() {
    const step = (event) => {
      const by = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
      if (!by) return;
      event.preventDefault();
      choose(KINDS[(KINDS.indexOf(draft.kind) + by + KINDS.length) % KINDS.length]);
      root.querySelector(`[data-kind="${draft.kind}"]`)?.focus();
    };
    return h(
      "div.us-seg.idp-kinds",
      { role: "radiogroup", "aria-label": t("Company sign-in"), onkeydown: step },
      KINDS.map((kind) => {
        const on = kind === draft.kind;
        return h(`button.us-seg-item${on ? ".on" : ""}`, { type: "button", role: "radio", "aria-checked": String(on), tabindex: on ? "0" : "-1", "data-kind": kind, onclick: () => choose(kind) }, kindName(kind));
      }),
    );
  }

  function choose(kind) {
    if (kind === draft.kind) return;
    draft.kind = kind;
    checked = null;
    paint();
  }

  function roleRow(row) {
    const group = h("input.input", { value: row.group, placeholder: t("Group"), "aria-label": t("Group"), spellcheck: "false", oninput: (event) => ((row.group = event.target.value), settle()) });
    const items = ROLES.map((role) => ({ label: roleName(role), on: role === row.role, run: () => ((row.role = role), paint()) }));
    const drop = () => ((draft.roles = draft.roles.filter((each) => each !== row)), paint());
    return h(
      "div.idp-role",
      {},
      group,
      icon("right", "idp-to"),
      picker(t("Role of {}", row.group || t("Group")), roleName(row.role), items),
      h("button.icon-btn", { type: "button", "aria-label": t("Remove"), "data-tip": t("Remove"), "data-side": "top", onclick: drop }, icon("x")),
    );
  }

  function roles() {
    const add = () => {
      draft.roles.push({ group: "", role: "viewer" });
      paint();
      root.querySelector(".idp-role:last-of-type input")?.focus();
    };
    const everyone = [{ label: t("No access"), on: !draft.everyone, run: () => ((draft.everyone = ""), paint()) }, ...ROLES.map((role) => ({ label: roleName(role), on: role === draft.everyone, run: () => ((draft.everyone = role), paint()) }))];
    const hours = h("input.input", { type: "number", min: "1", max: "24", step: "1", value: draft.hours, placeholder: "8", "aria-label": t("Hours a sign-in lasts"), oninput: (event) => ((draft.hours = event.target.value), settle()) });
    return h(
      "div.idp-group",
      {},
      h("span.us-label", {}, t("Roles by group")),
      draft.roles.map(roleRow),
      h("button.btn.us-add", { type: "button", onclick: add }, icon("plus"), t("Add group")),
      h(
        "div.us-pair",
        {},
        h("div.us-field", {}, h("span.us-label", {}, t("Everyone else")), picker(t("Everyone else"), draft.everyone ? roleName(draft.everyone) : t("No access"), everyone)),
        h("label.us-field", {}, h("span.us-label", {}, t("Hours a sign-in lasts")), hours),
      ),
    );
  }

  function places() {
    if (draft.kind === "none") return null;
    if (!told.url) return h("p.set-problem", {}, t("Set the address people open first: {} server url https://…", brand.name));
    return h("div.idp-group", {}, h("span.us-label", {}, t("For your identity provider")), placesOf(told, draft.kind).map((each) => copyRow(each.name, each.value)));
  }

  function foot() {
    const dirty = changed(draft, told);
    const test = draft.kind === "none" ? null : h("button.btn", { type: "button", disabled: busy, onclick: tryIt }, t("Test sign-in"));
    const result = checked ? h(`span.idp-result${checked.ok ? ".pass" : ".bad"}`, { role: "status" }, checked.ok ? icon("check") : null, checked.text) : null;
    return h(
      "div.idp-foot",
      {},
      test,
      result,
      h("span.grow"),
      h("button.btn.ghost", { type: "button", disabled: busy || !dirty, onclick: discard }, t("Discard")),
      h("button.btn.primary", { type: "button", disabled: busy || !dirty, onclick: save }, t("Save")),
    );
  }

  function form() {
    const fields = FIELDS[draft.kind].map(field);
    if (draft.kind === "oidc") fields.splice(2, 0, secret());
    return h(
      "div.idp-card",
      {},
      kinds(),
      fields.length ? h("div.us-pair.idp-fields", {}, fields) : null,
      draft.kind === "none" ? null : roles(),
      places(),
      problem ? h("p.set-problem", { role: "alert" }, problem) : null,
      foot(),
    );
  }

  function paint() {
    if (!told) return;
    const restart = told.restart ? h("span.idp-restart", { "data-tip": t("The server uses these settings once it restarts"), "data-side": "top" }, t("Restart to apply")) : null;
    replace(root, h("section.set-section", {}, h("div.set-head", {}, h("h2", {}, t("Company sign-in")), restart), form()), scim);
  }

  function settle() {
    const now = root.querySelector(".idp-foot");
    if (now) now.replaceWith(foot());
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

  async function save() {
    busy = true;
    problem = "";
    settle();
    const next = await ask("PUT", "/api/company", bodyOf(draft), true);
    busy = false;
    if (!next) return paint();
    checked = null;
    took(next);
    directory.update(next);
  }

  async function tryIt() {
    busy = true;
    checked = null;
    settle();
    problem = "";
    const reached = await ask("POST", "/api/company/test", bodyOf(draft), true);
    busy = false;
    checked = reached ? { ok: true, text: t("Reached {}", reached.reached) } : { ok: false, text: problem };
    problem = "";
    paint();
  }

  const directory = mountScim(scim, { ask, took: (next) => took(next, true) });

  async function load() {
    const next = await ask("GET", "/api/company");
    if (!next) return;
    took(next);
    directory.update(next);
  }

  load();
  return { destroy: () => root.remove() };
}
