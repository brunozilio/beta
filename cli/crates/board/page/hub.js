import { h, icon, replace } from "./dom.js";
import { api, attempt } from "./app.js";
import { hubAction } from "./connect.js";
import { t } from "./words.js";

const EVERY = 3000;
const ASKED = { cancel: ["POST", "/api/github/cancel"], disconnect: ["DELETE", "/api/github"], use: ["POST", "/api/github"], connect: ["POST", "/api/github"] };

export function githubSession(show) {
  let timer = 0;
  let stopped = false;

  function told(now) {
    clearTimeout(timer);
    if (stopped) return;
    show(now);
    if (now.pending && !now.pending.problem && !stopped) timer = setTimeout(load, EVERY);
  }

  async function load() {
    const now = await attempt(() => api("GET", "/api/github"));
    if (now) told(now);
  }

  async function run(action) {
    const asked = ASKED[action];
    if (!asked) return;
    const now = await attempt(() => api(...asked));
    if (now) told(now);
    else load();
  }

  function stop() {
    stopped = true;
    clearTimeout(timer);
  }

  load();
  return { run, stop };
}

export function githubRow(element, connected) {
  let outside = false;

  function signing(pending) {
    if (pending.problem) return h("p.sign-problem", { role: "alert" }, pending.problem);
    return h(
      "div.sign-row",
      {},
      h("a.btn.primary.sign-link", { href: pending.url, target: "_blank", rel: "noreferrer" }, t("Open the sign-in page"), icon("external")),
      pending.code ? h("p.sign-code", {}, t("Code"), h("code", {}, pending.code)) : null,
    );
  }

  function paint(now) {
    if (!element.isConnected) return session.stop();
    if (now.connected && outside) {
      session.stop();
      return connected();
    }
    outside = !now.connected;
    const action = hubAction(now);
    const own = action === "disconnect";
    const label = { cancel: t("Cancel"), disconnect: t("Disconnect"), use: t("Use mine"), connect: t("Connect") }[action];
    const button = label ? h(`button.btn${action === "cancel" || own ? ".ghost" : ""}`, { type: "button", onclick: (event) => ((event.currentTarget.disabled = true), session.run(action)) }, label) : null;
    replace(
      element,
      h("div.use-head", {}, icon("github", "icon-l"), h("h2", {}, "GitHub"), now.connected ? h("span.use-note", {}, now.login) : null, now.connected && !own && now.own ? h("span.status-pill", {}, t("From the server")) : null, h("span.grow"), button),
      now.pending ? signing(now.pending) : null,
    );
  }

  const session = githubSession(paint);
}
