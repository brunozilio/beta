import { h, icon, replace } from "./dom.js";
import { api, attempt, state, toast } from "./app.js";

function draftOf(project) {
  return project
    ? { id: project.id, name: project.name, folders: project.folders.length ? [...project.folders] : [""], jira: project.jira, confluence: project.confluence, zephyr: project.zephyr, context: project.context }
    : { id: "", name: "", folders: [""], jira: "", confluence: "", zephyr: "", context: "" };
}

export function mountProjects(root, chosen) {
  const list = h("nav.proj-list", { "aria-label": "Projects" });
  const body = h("div.proj-body");
  const tabbar = h("div.tabbar", {}, h("div.tabs", {}, h("div.tab.on", {}, icon("repo"), h("span", {}, "Projects"))), h("div.tools"));
  root.append(h("section.pane.proj-pane", {}, tabbar, h("div.proj", {}, list, body)));

  let selected = chosen || state.projects[0]?.id || "";
  let draft = draftOf(state.projects.find((project) => project.id === selected));
  let dirty = false;
  let saving = false;

  function pick(id) {
    if (dirty && !window.confirm("Leave without saving the changes to this project?")) return;
    selected = id;
    draft = draftOf(state.projects.find((project) => project.id === id));
    dirty = false;
    history.replaceState(null, "", id ? `#/projects/${id}` : "#/projects/new");
    paint();
    body.querySelector("input")?.focus();
  }

  function change(field, value) {
    draft[field] = value;
    dirty = true;
    paintActions();
  }

  async function save() {
    if (saving) return;
    saving = true;
    paintActions();
    const sent = { ...draft, folders: draft.folders.map((folder) => folder.trim()).filter(Boolean) };
    const saved = await attempt(() => (draft.id ? api("PUT", `/api/projects/${draft.id}`, sent) : api("POST", "/api/projects", sent)));
    saving = false;
    if (!saved) return paintActions();
    const fresh = await api("GET", "/api/state").catch(() => null);
    if (fresh) state.projects = fresh.projects;
    selected = saved.id;
    draft = draftOf(state.projects.find((project) => project.id === saved.id) || saved);
    dirty = false;
    state.lastProject ||= saved.id;
    history.replaceState(null, "", `#/projects/${saved.id}`);
    toast(`${saved.name} saved`);
    paint();
  }

  async function remove() {
    if (!draft.id || !window.confirm(`Delete the project “${draft.name}”? Its folders and repositories are not touched.`)) return;
    const done = await attempt(() => api("DELETE", `/api/projects/${draft.id}`));
    if (!done) return;
    state.projects = state.projects.filter((project) => project.id !== draft.id);
    dirty = false;
    pick(state.projects[0]?.id || "");
  }

  const actions = h("div.proj-actions");
  function paintActions() {
    replace(
      actions,
      draft.id ? h("button.btn.ghost.danger", { onclick: remove }, icon("trash"), "Delete project") : null,
      h("span.grow"),
      dirty ? h("span.proj-unsaved", {}, "Unsaved changes") : null,
      h("button.btn.blue", { disabled: saving || !dirty, onclick: save }, saving ? "Saving…" : draft.id ? "Save" : "Create project"),
    );
  }

  function field(label, hint, input) {
    return h("label.proj-field", {}, h("span.proj-label", {}, label), input, hint ? h("span.proj-hint", {}, hint) : null);
  }

  function text(name, placeholder, extra = {}) {
    return h("input.input", { value: draft[name], placeholder, spellcheck: false, oninput: (event) => change(name, event.target.value), ...extra });
  }

  function folders() {
    const project = state.projects.find((each) => each.id === draft.id);
    const rows = draft.folders.map((folder, index) =>
      h(
        "div.proj-folder",
        {},
        icon("repo"),
        h("input.input.mono", {
          value: folder,
          placeholder: "/Users/you/work/shop-api",
          spellcheck: false,
          "aria-label": `Folder ${index + 1}`,
          oninput: (event) => {
            draft.folders[index] = event.target.value;
            change("folders", draft.folders);
          },
          onkeydown: (event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              addFolder();
            }
          },
        }),
        h(
          "button.icon-btn",
          {
            title: "Remove the folder",
            "aria-label": "Remove the folder",
            disabled: draft.folders.length === 1 && !folder,
            onclick: () => {
              draft.folders.splice(index, 1);
              if (!draft.folders.length) draft.folders.push("");
              change("folders", draft.folders);
              paintForm();
            },
          },
          icon("x"),
        ),
      ),
    );
    return h(
      "div.proj-field",
      {},
      h("span.proj-label", {}, "Folders"),
      h("div.proj-folders", {}, rows),
      h("button.link.proj-add", { onclick: addFolder }, icon("plus"), "Add folder"),
      h("span.proj-hint", {}, "A folder with .git is one repository; a folder without it adds every repository one level down. Each task gets its own worktree of each repository."),
      project?.repos?.length
        ? h("div.proj-repos", {}, h("span", {}, `${project.repos.length} ${project.repos.length === 1 ? "repository" : "repositories"}:`), project.repos.map((repo) => h("span.ref-chip", { title: repo.path }, repo.name)))
        : project
          ? h("div.proj-repos.warn", {}, "No git repository found in these folders yet.")
          : null,
    );
  }

  function addFolder() {
    draft.folders.push("");
    change("folders", draft.folders);
    paintForm();
    const inputs = body.querySelectorAll(".proj-folder input");
    inputs[inputs.length - 1]?.focus();
  }

  function paintForm() {
    const used = state.cards.filter((card) => card.project === draft.id && card.column !== "done").length;
    replace(
      body,
      h(
        "div.proj-form",
        {},
        h("h1", {}, draft.id ? draft.name || "Untitled project" : "New project"),
        draft.id ? h("p.proj-sub", {}, used ? `${used} open ${used === 1 ? "task" : "tasks"}` : "No open tasks") : h("p.proj-sub", {}, "Tasks are created inside a project and stay in it."),
        field("Name", "", text("name", "Shop", { autofocus: !draft.id })),
        folders(),
        h(
          "div.proj-grid",
          {},
          field("Jira space", "Issues of this space become tasks when you sync Jira", text("jira", "SHOP")),
          field("Confluence space", "Where the agent reads and writes documentation", text("confluence", "SHOP")),
          field("Zephyr project", "Where test cases and cycles live", text("zephyr", "SHOP")),
        ),
        field(
          "Context",
          "Beta reads this at the start of every task of the project, and adds what it learns (accounts, environments, conventions). Never keep secrets here.",
          h("textarea.input.proj-context", {
            rows: 10,
            placeholder: "AWS: production in account 1234 (profile shop-prod, eu-west-1); staging in 5678 (profile shop-stg)\nDeploys go through ArgoCD from main\nThe API and the web app share the contracts in shop-contracts",
            spellcheck: false,
            value: draft.context,
            oninput: (event) => change("context", event.target.value),
          }),
        ),
        actions,
      ),
    );
    paintActions();
  }

  function paintList() {
    replace(
      list,
      h("div.proj-list-head", {}, h("span", {}, "PROJECTS"), h("button.icon-btn", { title: "New project", "aria-label": "New project", onclick: () => pick("") }, icon("plus", "icon-l"))),
      state.projects.map((project) =>
        h(
          `button.proj-row${project.id === selected ? ".on" : ""}`,
          { onclick: () => pick(project.id) },
          h("span.name", {}, project.name),
          h("span.count", {}, String(project.repos?.length ?? 0)),
        ),
      ),
      selected ? null : h("button.proj-row.on", {}, h("span.name", {}, "New project")),
      state.projects.length ? null : h("p.proj-empty", {}, "Create a project to start: name it, add its folders and the spaces it uses."),
    );
  }

  function paint() {
    paintList();
    paintForm();
  }

  function beforeLeave(event) {
    if (!dirty) return;
    event.preventDefault();
  }
  window.addEventListener("beforeunload", beforeLeave);

  paint();
  return {
    update: () => {
      if (!dirty) paintList();
    },
    destroy: () => window.removeEventListener("beforeunload", beforeLeave),
  };
}
