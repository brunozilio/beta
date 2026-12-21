import { h, icon, replace } from "./dom.js";
import { hubAction, repainted, stateOf, walkedAway } from "./connect.js";
import { githubSession } from "./hub.js";
import { t } from "./words.js";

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
  let sure = false;
  let sureTimer = 0;

  function press(action) {
    if (action !== "disconnect") return session.run(action);
    clearTimeout(sureTimer);
    if (!sure) {
      sure = true;
      sureTimer = setTimeout(() => ((sure = false), paint()), SURE);
      return paint();
    }
    sure = false;
    session.run("disconnect");
  }

  function button(action) {
    const label = { cancel: t("Cancel"), disconnect: sure ? t("Confirm") : t("Disconnect"), use: t("Use mine"), connect: t("Connect") }[action];
    if (!label) return null;
    const ghost = action === "cancel" || action === "disconnect";
    return h(`button.btn${ghost ? ".ghost" : ""}${action === "disconnect" && sure ? ".sure" : ""}`, { type: "button", "data-keep": "github", onclick: () => press(action), onblur: () => sure && walkedAway() && setTimeout(() => ((sure = false), paint())) }, label);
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
    const line = h(
      "div.set-line",
      {},
      h("span.set-tile", {}, icon("github")),
      h("span.set-two", {}, h("span.set-name", {}, "GitHub", from), now.connected && now.login ? h("span.set-sub", {}, now.login) : null),
      stateOf(now.connected, waiting ? t("Waiting for approval") : ""),
      button(hubAction(now)),
    );
    repainted(() => replace(element, line, below(now.pending)));
  }

  function show(told) {
    const before = now?.connected;
    now = told;
    paint();
    if (before !== now.connected) changed();
  }

  const session = githubSession(show);
  return {
    element,
    connected: () => Boolean(now?.connected),
    stop: () => {
      session.stop();
      clearTimeout(sureTimer);
    },
  };
}
