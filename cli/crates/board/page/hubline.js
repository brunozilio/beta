import { h, icon, replace } from "./dom.js";
import { api, attempt } from "./app.js";
import { hubAction, stateOf } from "./connect.js";
import { t } from "./words.js";

const EVERY = 3000;
const SURE = 4000;

function code(text) {
  return h(
    "span.cn-code",
    { "aria-label": t("Code {}", text) },
    [...text].map((letter) => (letter === "-" ? h("i") : h("kbd", {}, letter))),
  );
}

export function hubLine(changed) {
  const element = h("li.set-item.off");
  let now = null;
  let timer = 0;
  let sure = false;
  let sureTimer = 0;
  let stopped = false;

  async function ask(method, path) {
    const told = await attempt(() => api(method, path));
    if (told) show(told);
    else load();
  }

  function press(action) {
    if (action === "cancel") return ask("POST", "/api/github/cancel");
    if (action !== "disconnect") return ask("POST", "/api/github");
    clearTimeout(sureTimer);
    if (!sure) {
      sure = true;
      sureTimer = setTimeout(() => ((sure = false), paint()), SURE);
      return paint();
    }
    sure = false;
    ask("DELETE", "/api/github");
  }

  function button(action) {
    const label = { cancel: t("Cancel"), disconnect: sure ? t("Confirm") : t("Disconnect"), use: t("Use mine"), connect: t("Connect") }[action];
    if (!label) return null;
    const ghost = action === "cancel" || action === "disconnect";
    return h(`button.btn${ghost ? ".ghost" : ""}${action === "disconnect" && sure ? ".sure" : ""}`, { type: "button", "data-keep": "github", onclick: () => press(action), onblur: () => sure && setTimeout(() => ((sure = false), paint())) }, label);
  }

  function below(pending) {
    if (!pending) return null;
    if (pending.problem) return h("p.set-problem", { role: "alert" }, pending.problem);
    return h(
      "div.set-below",
      {},
      h("a.btn.primary", { href: pending.url, target: "_blank", rel: "noreferrer" }, t("Open the sign-in page"), icon("external")),
      pending.code ? code(pending.code) : null,
    );
  }

  function paint() {
    if (!now) return;
    const waiting = now.pending && !now.pending.problem;
    element.classList.toggle("off", !now.connected);
    const from = now.connected && now.from !== "own" && now.own ? h("span.set-badge", {}, t("From the server")) : null;
    replace(
      element,
      h(
        "div.set-line",
        {},
        h("span.set-tile", {}, icon("github")),
        h("span.set-two", {}, h("span.set-name", {}, "GitHub", from), now.connected && now.login ? h("span.set-sub", {}, now.login) : null),
        stateOf(now.connected, waiting ? t("Waiting for approval") : ""),
        button(hubAction(now)),
      ),
      below(now.pending),
    );
  }

  function show(told) {
    const before = now?.connected;
    now = told;
    clearTimeout(timer);
    paint();
    if (before !== now.connected) changed();
    if (now.pending && !now.pending.problem && !stopped) timer = setTimeout(load, EVERY);
  }

  async function load() {
    const told = await attempt(() => api("GET", "/api/github"));
    if (told && !stopped) show(told);
  }

  load();
  return {
    element,
    connected: () => Boolean(now?.connected),
    stop: () => {
      stopped = true;
      clearTimeout(timer);
      clearTimeout(sureTimer);
    },
  };
}
