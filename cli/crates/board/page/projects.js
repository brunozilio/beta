import { h, icon, replace } from "./dom.js";
import { api, attempt, open, state, toast } from "./app.js";
import { createEditor } from "./editor.js";
import { repositoriesField } from "./folders.js";
import { openMenu } from "./menu.js";
import { initials } from "./rail.js";
import { KEPT, changed, optionsOf, strangers, valueOf } from "./squads.js";
import { many, t } from "./words.js";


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

export function mountSquads(root, view) {
  return mountProjects(root, view.id);
}

function refused(root) {
  root.append(h("section.sq-refused", {}, icon("team", "icon-l"), h("h1", {}, t("Only administrators manage squads")), h("button.btn", { type: "button", onclick: () => open({ name: "board" }) }, t("Back to the board"))));
  return { update: () => {} };
}

export function mountProjects(root, wanted) {
  if (!state.may.manage) return refused(root);
  const list = h("nav.sq-list", { "aria-label": t("Squads") });
  const body = h("div.sq-body");
  root.append(h("section.sq", {}, list, body));

  let sources = null;
  let people = state.people || [];
  let selected = wanted === "new" ? "" : wanted || state.projects[0]?.id || "";
  let draft = {};
  let saving = false;

  const savedOf = () => state.projects.find((project) => project.id === selected) || null;
  const fields = () => [...KEPT, ...(sources || []).map((source) => source.field)];
  const dirty = () => changed(draft, savedOf(), fields());
  const fresh = () => (draft = Object.fromEntries(fields().map((field) => [field, valueOf(savedOf(), field)])));
  fresh();

  function pick(id) {
    if (id === selected && id) return;
    if (dirty() && !window.confirm(t("Discard unsaved changes?"))) return;
    selected = id;
    fresh();
    history.replaceState(null, "", id ? `#/projects/${id}` : "#/projects/new");
    paint();
    body.querySelector("input")?.focus();
  }

  function change(field, value) {
    draft[field] = value;
    paintActions();
  }

  async function reload() {
    const now = await api("GET", "/api/state").catch(() => null);
    if (!now) return;
    state.projects = now.projects;
    people = now.people || people;
  }

  async function save() {
    if (saving || !dirty()) return;
    saving = true;
    paintActions();
    const sent = { ...draft };
    const saved = await attempt(() => (selected ? api("PUT", `/api/projects/${selected}`, sent) : api("POST", "/api/projects", sent)));
    saving = false;
    if (!saved) return paintActions();
    await reload();
    if (!state.projects.some((project) => project.id === saved.id)) state.projects = [...state.projects, saved];
    selected = saved.id;
    fresh();
    state.lastProject ||= saved.id;
    history.replaceState(null, "", `#/projects/${saved.id}`);
    toast(t("{} saved", saved.name));
    paint();
  }

  function discard() {
    fresh();
    paintForm();
  }

  async function remove() {
    const done = await attempt(() => api("DELETE", `/api/projects/${selected}`));
    if (!done) return;
    state.projects = state.projects.filter((project) => project.id !== selected);
    selected = "";
    fresh();
    pick(state.projects[0]?.id || "");
  }

  function askRemove(event) {
    const anchor = event.currentTarget;
    const name = savedOf()?.name || "";
    openMenu({ anchor, label: t("Delete"), side: "top", groups: [{ label: t("Delete “{}”? Its folders stay on disk.", name), items: [{ label: t("Delete"), icon: "trash", run: remove }] }] });
  }

  const actions = h("div.sq-actions");
  function paintActions() {
    const now = dirty();
    const used = selected ? state.cards.filter((card) => card.project === selected && card.column !== "done").length : 0;
    replace(
      actions,
      h("button.btn.primary", { type: "submit", disabled: saving || !now }, saving ? t("Saving…") : selected ? t("Save") : t("Create")),
      h("button.btn.ghost", { type: "button", disabled: saving || !now, onclick: discard }, t("Discard")),
      h("span.sq-grow"),
      used ? h("span.sq-used", {}, many("{} open task", "{} open tasks", used)) : null,
      selected ? h("button.btn.ghost.danger", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", onclick: askRemove }, icon("trash"), t("Delete")) : null,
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

  const nameOf = (id) => people.find((each) => each.id === id)?.name || id;

  let paintMembers = () => {};
  function members() {
    const box = h("div.sq-chips");
    const paint = () =>
      replace(
        box,
        draft.members.map((id) =>
          h(
            "span.chip.sq-person",
            {},
            h("span.avatar", { "aria-hidden": "true" }, initials(nameOf(id))),
            h("span", {}, nameOf(id)),
            h("button", { type: "button", "data-tip": t("Remove"), "data-side": "top", "aria-label": t("Remove {}", nameOf(id)), onclick: () => (change("members", draft.members.filter((one) => one !== id)), paint()) }, icon("x")),
          ),
        ),
        add,
      );
    const add = h("button.chip.sq-add", {
      type: "button",
      "aria-haspopup": "dialog",
      "aria-expanded": "false",
      onclick: () => {
        const items = strangers(people, draft.members).map((each) => ({ label: each.name || each.id, icon: "person", run: () => (change("members", [...draft.members, each.id]), paint()) }));
        openMenu({ anchor: add, label: t("Add person"), groups: [{ items }], search: true, placeholder: t("Search people…"), empty: t("Everyone is in this squad") });
      },
    }, icon("plus"), h("span", {}, t("Add person")));
    paint();
    paintMembers = paint;
    return box;
  }

  function space(source) {
    const head = h("span.sq-label.sq-marked", {}, mark(source), source.name);
    const value = draft[source.field] || "";
    if (!source.connected) {
      const still = h("div.input.sq-pick.still", {}, h("span.sq-none", {}, t("Not connected")), h("button.sq-link", { type: "button", onclick: () => open({ name: "settings", id: "server" }) }, t("Connect")));
      return h("div.sq-field", {}, head, still);
    }
    if (!source.spaces) {
      const typed = h("input.input", { value, placeholder: t("Key"), title: source.problem || "", "aria-label": source.name, spellcheck: false, oninput: (event) => change(source.field, event.target.value) });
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
        groups: [{ items: [{ label: t("None"), on: !value, run: () => choose("") }] }, { label: source.name, items: options.map((each) => ({ label: each.name, on: each.key === value, run: () => choose(each.key) })) }],
      });
    return h("div.sq-field", {}, head, button);
  }

  const spaces = h("div.sq-spaces");
  function paintSpaces() {
    replace(spaces, sources ? sources.map(space) : h("div.sq-field", {}, h("span.sq-label", {}, t("Loading…"))));
  }

  function paintForm() {
    paintSpaces();
    repos.update();
    const name = h("input.input", { value: draft.name, spellcheck: false, autofocus: !selected, oninput: (event) => change("name", event.target.value) });
    const editor = createEditor({ value: draft.context, label: t("Context"), placeholder: t("What should the agent know before it starts?"), onChange: (value) => change("context", value) });
    replace(
      body,
      h(
        "form.sq-form",
        { "aria-label": savedOf()?.name || t("New squad"), onsubmit: (event) => (event.preventDefault(), save()) },
        field(t("Name"), name, "label"),
        field(t("Members"), members()),
        field(t("Repositories"), repos.element),
        spaces,
        field(t("Context"), editor),
        actions,
      ),
    );
    paintActions();
  }

  function paintList() {
    replace(
      list,
      h("button.sq-new", { type: "button", onclick: () => pick("") }, icon("plus"), t("New squad")),
      h(
        "ul",
        {},
        state.projects.map((project) => h("li", {}, h(`button.sq-row${project.id === selected ? ".on" : ""}`, { type: "button", "aria-current": project.id === selected ? "true" : null, onclick: () => pick(project.id) }, h("span", {}, project.name)))),
        selected ? null : h("li", {}, h("button.sq-row.on", { type: "button", "aria-current": "true" }, h("span", {}, t("New squad")))),
      ),
    );
  }

  function paint() {
    paintList();
    paintForm();
  }

  function beforeLeave(event) {
    if (dirty()) event.preventDefault();
  }
  window.addEventListener("beforeunload", beforeLeave);

  attempt(() => api("GET", "/api/spaces")).then((found) => {
    sources = found?.sources || [];
    for (const source of sources) if (!(source.field in draft)) draft[source.field] = valueOf(savedOf(), source.field);
    if (body.isConnected) paintSpaces(), paintActions();
  });
  if (!state.people)
    api("GET", "/api/state")
      .then((now) => {
        people = now.people || [];
        if (body.isConnected) paintMembers();
      })
      .catch(() => {});

  paint();
  return {
    update: () => {
      if (!dirty()) paintList();
    },
    keep: () => ({ selected, draft }),
    take: (held) => {
      ({ selected, draft } = held);
      paint();
    },
    destroy: () => window.removeEventListener("beforeunload", beforeLeave),
  };
}
