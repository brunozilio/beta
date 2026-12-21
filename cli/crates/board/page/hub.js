import { h, icon, replace } from "./dom.js";
import { api, attempt } from "./app.js";
import { t } from "./words.js";

const EVERY = 3000;

export function githubRow(element) {
  let timer = null;

  function signing(pending) {
    if (pending.problem) return h("p.sign-problem", { role: "alert" }, pending.problem);
    return h(
      "div.sign-row",
      {},
      h("a.btn.primary.sign-link", { href: pending.url, target: "_blank", rel: "noreferrer" }, t("Open the sign-in page"), icon("external")),
      h("p.sign-code", {}, t("Code"), h("code", {}, pending.code)),
    );
  }

  function paint(now) {
    clearTimeout(timer);
    const waiting = now.pending && !now.pending.problem;
    const own = now.connected && now.from === "own";
    const button = waiting
      ? h("button.btn.ghost", { onclick: () => ask("POST", "/api/github/cancel") }, t("Cancel"))
      : own
        ? h("button.btn.ghost", { onclick: () => ask("DELETE", "/api/github") }, t("Disconnect"))
        : now.own
          ? h("button.btn", { onclick: connect }, now.connected ? t("Use mine") : t("Connect"))
          : null;
    replace(
      element,
      h("div.use-head", {}, icon("github", "icon-l"), h("h2", {}, "GitHub"), now.connected ? h("span.use-note", {}, now.login) : null, now.connected && !own && now.own ? h("span.status-pill", {}, t("From the server")) : null, h("span.grow"), button),
      now.pending ? signing(now.pending) : null,
    );
    if (waiting) timer = setTimeout(() => element.isConnected && load(), EVERY);
  }

  async function ask(method, path) {
    const now = await attempt(() => api(method, path));
    if (now) paint(now);
    else load();
  }

  function connect(event) {
    event.currentTarget.disabled = true;
    ask("POST", "/api/github");
  }

  async function load() {
    const now = await attempt(() => api("GET", "/api/github"));
    if (now) paint(now);
  }

  load();
  return load;
}
