import { h, replace } from "./dom.js";
import { api, attempt } from "./app.js";
import { t } from "./words.js";

export function mountPermissions(body) {
  const choices = [
    { id: "providers", name: t("Connect their own AI accounts"), sandbox: true },
    { id: "tools", name: t("Connect their own tools"), sandbox: true },
    { id: "shared", name: t("Use the server's accounts") },
    { id: "projects", name: t("Add projects from their GitHub") },
  ];

  function paint(now) {
    replace(
      body,
      h(
        "div.use-list",
        {},
        h("div.set-head", {}, h("h1", {}, t("People may"))),
        choices.map((choice) =>
          h(
            "label.set-toggle",
            {},
            h("span", {}, choice.name, choice.sandbox && !now.sandboxed ? h("span.use-note", {}, t("Needs the sandbox")) : null),
            h("input", { type: "checkbox", role: "switch", checked: now[choice.id], onchange: (event) => change(choice.id, event.target.checked) }),
          ),
        ),
      ),
    );
  }

  async function change(id, on) {
    const now = await attempt(() => api("PUT", "/api/permissions", { [id]: on }));
    if (now) paint(now);
    else load();
  }

  async function load() {
    const now = await attempt(() => api("GET", "/api/permissions"));
    if (now) paint(now);
  }

  load();
  return {};
}
