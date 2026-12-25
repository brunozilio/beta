import { h, icon, replace } from "./dom.js";
import { api, attempt, open, render, state, toast } from "./app.js";
import { autonomyField } from "./autonomy.js";
import { repositoriesField } from "./folders.js";
import { openMenu, toggleMenu } from "./menu.js";
import { avatar, squadBadge } from "./avatar.js";
import { toggled } from "./paths.js";
import { steersItself, typing } from "./rail.js";
import { rulesField } from "./rules.js";
import { restore, sash } from "./sash.js";
import { spentPath, usedView } from "./limits.js";
import { KEPT, editsOf, moved, optionsOf, valueOf } from "./squads.js";
import { roleName } from "./people.js";
import { currency, t } from "./words.js";

const PAUSE = 900;
const AT_ONCE = ["folders", "members"];
let begun = null;

const FACE = () => ({ tag: "span.sq-face", people: state.people });

function mark(source) {
  if (!source.mark) return h("span.sq-mark.letter", { "aria-hidden": "true" }, source.name.slice(0, 1));
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", "sq-mark");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", source.mark);
  path.setAttribute("fill", "currentColor");
  svg.append(path);
  return svg;
}

export function mountSquads(root, view, tools) {
  return mountSquad(root, view.id, tools);
}

function refused(root) {
  root.append(h("section.sq-refused", {}, icon("team", "icon-l"), h("h1", {}, t("Only administrators manage squads")), h("button.btn", { type: "button", onclick: () => open({ name: "board" }) }, t("Back to the board"))));
  return { update: () => {}, foot: null };
}

function mountSquad(root, wanted, tools) {
  if (!state.may.manage) return refused(root);
  restore("squads-w");
  const list = h("nav.sq-list", { "aria-label": t("Squads") });
  const border = sash({ name: "squads-w", label: t("Resize the squads"), measure: () => list.getBoundingClientRect().width, bounds: () => ({ min: 220, max: Math.min(480, window.innerWidth * 0.4) }) });
  const body = h("div.sq-body");
  root.append(h("section.sq", {}, list, border, body));

  let sources = null;
  let selected = wanted === "new" ? "" : wanted || state.projects[0]?.id || "";
  let draft = {};
  let base = {};
  let creating = false;
  let pending = 0;
  let turn = Promise.resolve();
  let timer = 0;
  let roles = null;
  const said = h("span.set-saved.sq-state", { role: "status" });
  tools?.append(said);

  const savedOf = () => state.projects.find((project) => project.id === selected) || null;
  const fields = () => [...KEPT, ...(sources || []).map((source) => source.field)];
  const edits = () => editsOf(draft, base, fields());
  const dirty = () => Object.keys(edits()).length > 0;
  function fresh() {
    base = Object.fromEntries(fields().map((field) => [field, valueOf(savedOf(), field)]));
    draft = { ...base, ...(selected ? null : begun) };
  }
  fresh();

  function pick(id, focus = true) {
    if (id === selected) return;
    leave();
    selected = id;
    fresh();
    tell("");
    shown();
    paint();
    if (!id && focus) body.querySelector("input")?.focus();
  }

  function leave() {
    if (!selected) return void (begun = dirty() ? { ...draft } : null);
    clearTimeout(timer);
    if (dirty()) save();
  }

  function shown() {
    state.view = { name: "projects", id: selected || "new" };
    history.replaceState(null, "", `#/projects/${state.view.id}`);
    render();
  }

  function change(field, value) {
    draft[field] = value;
    if (!selected) return paintActions();
    clearTimeout(timer);
    tell("saving");
    timer = setTimeout(save, AT_ONCE.includes(field) ? 0 : PAUSE);
  }

  async function reload() {
    const now = await api("GET", "/api/state?brief=1").catch(() => null);
    if (!now) return;
    state.projects = now.projects;
    if (Array.isArray(now.people)) state.people = now.people;
  }

  function tell(step) {
    const says = { saving: () => t("Saving…"), saved: () => [icon("check"), t("Saved")], name: () => t("Write a name"), failed: () => [t("Not saved"), h("button.btn.ghost", { type: "button", onclick: save }, t("Try again"))] };
    said.classList.toggle("off", step !== "saved");
    replace(said, says[step]?.() || null);
  }

  function save() {
    clearTimeout(timer);
    const [id, was] = [selected, base];
    const sent = edits();
    if (!Object.keys(sent).length) return pending || tell("");
    if ("name" in sent && !sent.name.trim()) return tell("name");
    const old = Object.fromEntries(Object.keys(sent).map((field) => [field, was[field]]));
    Object.assign(was, sent);
    pending += 1;
    tell("saving");
    turn = turn.then(() => put(id, sent, () => Object.assign(was, old)));
  }

  async function put(id, sent, undo) {
    const saved = await attempt(() => api("PUT", `/api/projects/${id}`, sent));
    pending -= 1;
    if (saved) state.projects = state.projects.map((project) => (project.id === id ? saved : project));
    else undo();
    if (list.isConnected && saved) paintList();
    if (list.isConnected && id === selected) tell(saved ? (pending ? "saving" : "saved") : "failed");
    render();
  }

  async function create() {
    if (creating || !draft.name.trim()) return;
    creating = true;
    paintActions();
    const saved = await attempt(() => api("POST", "/api/projects", { ...draft }));
    creating = false;
    if (!saved) return paintActions();
    begun = null;
    await reload();
    if (!state.projects.some((project) => project.id === saved.id)) state.projects = [...state.projects, saved];
    selected = saved.id;
    fresh();
    shown();
    toast(t("{} created", saved.name));
    paint();
  }

  function discard() {
    begun = null;
    fresh();
    paintForm();
  }

  async function remove(id) {
    const name = state.projects.find((project) => project.id === id)?.name || "";
    if (!(await attempt(() => api("DELETE", `/api/projects/${id}`)))) return;
    state.projects = state.projects.filter((project) => project.id !== id);
    if (id === selected) {
      clearTimeout(timer);
      selected = state.projects[0]?.id || "";
      fresh();
      shown();
    }
    toast(t("{} deleted", name));
    paint();
  }

  function more(id, label) {
    const tip = t("Squad actions");
    const button = h("button.icon-btn.sq-more", { type: "button", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": `${tip}: ${label}`, "data-tip": tip, "data-side": "top" }, icon("more"));
    button.addEventListener("click", () => toggleMenu({ anchor: button, label: tip, side: "bottom-end", groups: [{ items: [{ label: t("Delete squad"), icon: "trash", sure: t("Click again: its folders stay"), run: () => remove(id) }] }] }));
    return button;
  }

  const actions = h("div.sq-actions");
  function paintActions() {
    if (selected) return replace(actions);
    replace(
      actions,
      h("button.btn.primary", { type: "submit", disabled: creating || !draft.name.trim() }, creating ? t("Creating…") : t("Create squad")),
      dirty() && !creating ? h("button.sq-quiet", { type: "button", onclick: discard }, t("Discard")) : null,
    );
  }

  function field(label, input, tag = "div") {
    return h(`${tag}.sq-field`, {}, h("span.sq-label", {}, label), input);
  }

  const repos = repositoriesField({
    folders: () => draft.folders,
    near: () => draft.folders.at(-1) || state.projects.flatMap((project) => project.folders).at(-1) || "",
    change: (folders) => change("folders", folders),
  });

  const nameOf = (id) => state.people.find((each) => each.id === id)?.name || id;

  async function roleOf(id) {
    roles ||= attempt(() => api("GET", "/api/people")).then((found) => Object.fromEntries((found?.people || []).filter((each) => each.role).map((each) => [each.id, roleName(each.role)])));
    return (await roles)[id] || "";
  }

  function members() {
    const box = h("div.sq-chips");
    const paint = () =>
      replace(
        box,
        draft.members.map((id) =>
          h(
            "span.chip.sq-person",
            {},
            avatar({ id, name: nameOf(id) }, FACE()),
            h("span", {}, nameOf(id)),
            h("button", { type: "button", "data-tip": t("Remove"), "data-side": "top", "aria-label": t("Remove {}", nameOf(id)), onclick: () => (change("members", draft.members.filter((one) => one !== id)), paint()) }, icon("x")),
          ),
        ),
        add,
      );
    const choose = async () => {
      const people = state.people.filter((each) => each.id);
      const sides = Object.fromEntries(await Promise.all(people.map(async (each) => [each.id, await roleOf(each.id)])));
      if (!add.isConnected) return;
      const items = () =>
        people.map((each) => ({
          label: each.name || each.id,
          side: sides[each.id],
          icon: avatar({ id: each.id, name: each.name || each.id }, FACE()),
          on: draft.members.includes(each.id),
          run: () => (change("members", toggled(draft.members, each.id)), paint()),
        }));
      toggleMenu({ keep: true, anchor: add, label: t("People"), groups: () => [{ label: t("People"), items: items() }], search: true, placeholder: t("Add person…") });
    };
    const add = h("button.chip.sq-add", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", onclick: choose }, icon("plus"), h("span", {}, t("Add person")));
    paint();
    return box;
  }

  function space(source) {
    const head = h("span.sq-label.sq-marked", {}, mark(source), source.name);
    const value = draft[source.field] || "";
    if (!source.connected) {
      const still = h("div.input.sq-pick.still", {}, h("span.sq-none", {}, t("Not connected")), h("button.sq-link", { type: "button", onclick: () => open({ name: "settings", id: "accounts" }) }, t("Connect")));
      return h("div.sq-field", {}, head, still);
    }
    if (!source.spaces) {
      const typed = h("input.input", { value, placeholder: t("Key"), "data-tip": source.problem || null, "aria-label": source.name, spellcheck: false, oninput: (event) => change(source.field, event.target.value) });
      return h("label.sq-field", {}, head, typed);
    }
    const options = optionsOf(source, value);
    const chosen = options.find((each) => each.key === value);
    const button = h(
      "button.input.sq-pick",
      { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", "aria-label": `${source.name}: ${chosen?.name || t("None")}` },
      chosen ? h("span.sq-value", {}, chosen.name) : h("span.sq-none", {}, t("None")),
      icon("down"),
    );
    const choose = (key) => {
      change(source.field, key);
      paintSpaces();
    };
    button.onclick = () =>
      openMenu({
        anchor: button,
        label: source.name,
        search: true,
        placeholder: t("Search…"),
        groups: [{ items: [{ label: t("None"), on: !value, run: () => choose("") }] }, { label: source.name, items: options.map((each) => ({ label: each.name, icon: mark(source), on: each.key === value, run: () => choose(each.key) })) }],
      });
    return h("div.sq-field", {}, head, button);
  }

  const spaces = h("div.sq-spaces");
  function paintSpaces() {
    replace(spaces, sources ? sources.map(space) : h("div.sq-field", {}, h("span.sq-label", {}, t("Loading…"))));
  }

  const used = h("div.sq-month", {});
  let month = null;

  function paintUsed() {
    replace(used, usedView(month?.id === selected ? { ...month, limit: Number(draft.limit) || 0 } : null, (each) => state.people.find((one) => one.id === each.id)?.name || each.name || (each.id === "-" ? t("Nobody") : each.id)));
  }

  async function loadUsed(id) {
    if (!id || month?.id === id) return;
    const found = await api("GET", spentPath(id)).catch(() => null);
    if (!found) return;
    month = { ...found, id };
    if (id === selected && used.isConnected) paintUsed();
  }

  function limit() {
    const typed = (event) => {
      event.target.value = event.target.value.replace(/\D/g, "").slice(0, 7);
      change("limit", event.target.value);
      paintUsed();
    };
    const input = h("input.input", { value: draft.limit, inputmode: "numeric", autocomplete: "off", placeholder: t("No limit"), "aria-label": t("Usage limit"), oninput: typed });
    paintUsed();
    loadUsed(selected);
    return h("div.sq-limit", {}, h("div.sq-money", {}, h("span", { "aria-hidden": "true" }, currency()), input, h("span", {}, t("per month"))), used);
  }

  function paintForm() {
    paintSpaces();
    repos.update();
    const name = h("input.input", { value: draft.name, spellcheck: false, oninput: (event) => change("name", event.target.value) });
    const context = h("textarea.input.sq-area", { placeholder: t("For example: prices are always in cents"), oninput: (event) => change("context", event.target.value) });
    context.value = draft.context;
    replace(
      body,
      h(
        "form.sq-form",
        { "aria-label": savedOf()?.name || t("New squad"), onsubmit: (event) => (event.preventDefault(), selected ? save() : create()) },
        field(t("Name"), name, "label"),
        field(t("Members"), members()),
        field(t("Usage limit"), limit()),
        field(t("Automatic review"), autonomyField({ now: () => draft.autonomy, change: (level) => change("autonomy", level) })),
        field(t("Repositories"), repos.element),
        spaces,
        field(t("Context"), context, "label"),
        actions,
        selected ? rulesField(selected) : null,
      ),
    );
    paintActions();
  }

  function row(id, label, quiet) {
    const on = id === selected;
    const button = h(`button.sq-row${quiet ? ".sq-new" : ""}${on ? ".on" : ""}`, { type: "button", "aria-current": on ? "true" : null, onclick: () => pick(id) }, squadBadge(id, label), h("span", {}, label));
    return h("li", {}, button, id ? more(id, label) : null);
  }

  function paintList() {
    replace(list, h("ul", {}, state.projects.map((project) => row(project.id, project.name, false)), row("", t("New squad"), true)));
  }

  function paint() {
    paintList();
    list.querySelector(".sq-row.on")?.scrollIntoView({ block: "nearest", inline: "nearest" });
    paintForm();
  }

  function onKey(event) {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target) || steersItself(event.key, event.target)) return;
    if (event.target?.closest?.(".sel") || (event.key !== "j" && event.key !== "k")) return;
    event.preventDefault();
    pick(moved([...state.projects.map((project) => project.id), ""], selected, event.key === "j" ? 1 : -1), false);
  }

  function beforeLeave(event) {
    if (pending || (selected && dirty())) event.preventDefault();
  }
  window.addEventListener("beforeunload", beforeLeave);
  document.addEventListener("keydown", onKey);

  attempt(() => api("GET", "/api/spaces")).then((found) => {
    sources = found?.sources || [];
    for (const source of sources) {
      base[source.field] ??= valueOf(savedOf(), source.field);
      draft[source.field] ??= base[source.field];
    }
    if (body.isConnected) paintSpaces(), paintActions();
  });
  paint();
  return {
    update: () => {
      if (!dirty()) paintList();
    },
    foot: null,
    keep: () => ({ selected, draft, base }),
    take: (held) => {
      ({ selected, draft, base } = held);
      paint();
    },
    destroy: () => {
      leave();
      window.removeEventListener("beforeunload", beforeLeave);
      document.removeEventListener("keydown", onKey);
    },
  };
}
