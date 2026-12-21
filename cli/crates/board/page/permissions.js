import { h, replace } from "./dom.js";
import { t } from "./words.js";

export function toggles(now) {
  return [
    { id: "providers", name: t("Connect their own AI accounts"), sandbox: true },
    { id: "tools", name: t("Connect their own tools"), sandbox: true },
    { id: "shared", name: t("Use the server's accounts") },
    { id: "projects", name: t("Add projects from their GitHub") },
  ].map((choice) => ({ id: choice.id, name: choice.name, on: Boolean(now[choice.id]), needs: Boolean(choice.sandbox && !now.sandboxed) }));
}

export function mountPermissions(body, ask) {
  function paint(now) {
    replace(
      body,
      h(
        "section.set-section",
        {},
        h("div.set-head", {}, h("h2", {}, t("People may"))),
        h(
          "ul.set-list",
          {},
          toggles(now).map((choice) =>
            h(
              "li.set-item",
              {},
              h(
                "label.set-line.set-toggle",
                {},
                h("span.set-two", {}, h("span.set-name", {}, choice.name), choice.needs ? h("span.set-sub", {}, t("Needs the sandbox")) : null),
                h("input", { type: "checkbox", role: "switch", checked: choice.on, onchange: (event) => change(choice.id, event.target.checked) }),
              ),
            ),
          ),
        ),
      ),
    );
  }

  async function change(id, on) {
    const now = await ask("PUT", "/api/permissions", { [id]: on });
    if (now) paint(now);
    else load();
  }

  async function load() {
    const now = await ask("GET", "/api/permissions");
    if (now) paint(now);
  }

  load();
  return {};
}
