import { h, replace } from "./dom.js";
import { many, t } from "./words.js";

const BEAT = 2000;
const PATIENCE = 4 * 60 * 1000;
const FREE = ["/api/stay", "/api/leave", "/api/server/update", "/api/server/update/now"];
const HELD = ".composer, .dock-starts, .actions, .stages-foot, .plan-bar, .set-in :is(button:not(.set-back), input, select, textarea)";

export const heldBack = (now, method, path) => Boolean(now?.phase) && method !== "GET" && !FREE.includes(path);

export function answered(told, { version, covered }) {
  if (told.gone) return "again";
  if (told.problem) return "cover";
  if (version && told.version !== version) return "again";
  if (told.updating?.phase === "installing") return "cover";
  return covered && !told.updating ? "lift" : "wait";
}

export const waitingSaid = (count) => (count ? many("Waiting for {} task to finish.", "Waiting for {} tasks to finish.", count) : "");

export function standing(now) {
  if (now.next) return { note: t("{} available", now.next), fresh: false };
  if (now.unread || !now.known) return { note: t("Cannot look for a newer version"), fresh: false };
  return { note: "", fresh: true };
}

const mark = () => h("span.working-mark", { "aria-hidden": "true" }, h("i"), h("i"), h("i"));

async function asked() {
  try {
    const response = await fetch("/api/server/updating", { cache: "no-store" });
    if (response.status === 401) return { gone: true };
    if (!response.ok) return { problem: true };
    return await response.json();
  } catch {
    return { problem: true };
  }
}

export function createUpdating({ state, ask, again, lifted }) {
  const app = document.getElementById("app");
  const root = document.documentElement;
  const seen = new MutationObserver(() => hold(true));
  let line = null;
  let cover = null;
  let since = 0;
  let timer = 0;
  let watched = false;

  function hold(on) {
    for (const each of document.querySelectorAll(on ? `#app :is(${HELD})` : "#app [data-held]")) {
      if (on === "held" in each.dataset) continue;
      each.inert = on;
      if (on) each.dataset.held = "";
      else delete each.dataset.held;
    }
    if (on && !watched) seen.observe(app, { childList: true, subtree: true });
    if (!on) seen.disconnect();
    watched = on;
  }

  function strip(count) {
    if (!line) {
      line = h("div.lock-line", {}, mark(), h("p", { role: "status" }), h("div.lock-acts"));
      document.body.prepend(line);
      root.classList.add("has-line");
      if (state.may.manage) replace(line.lastChild, h("button.btn.ghost", { type: "button", onclick: () => ask("POST", "/api/server/update/now") }, t("Don't wait")), h("button.btn", { type: "button", onclick: () => ask("DELETE", "/api/server/update") }, t("Cancel")));
    }
    const said = [waitingSaid(count), t("You can look, but not change anything.")].filter(Boolean).join(" ");
    if (line.dataset.said === said) return;
    line.dataset.said = said;
    replace(line.children[1], h("strong", {}, t("Update on the way.")), " ", said);
  }

  function unstrip() {
    if (!line) return;
    line.remove();
    line = null;
    root.classList.remove("has-line");
  }

  function covering() {
    if (!cover) {
      since = Date.now();
      cover = h("div.lock", { role: "dialog", "aria-modal": "true", "aria-label": t("Updating"), tabindex: "-1" }, h("div.lock-in", { role: "status" }, mark(), h("strong", {}, t("Updating")), h("p")));
      document.body.append(cover);
      app.inert = true;
      cover.focus();
    }
    const late = Date.now() - since > PATIENCE;
    const told = cover.querySelector("p");
    if (late && !told.textContent) told.textContent = t("The server has not come back yet.");
  }

  function uncover() {
    if (!cover) return;
    cover.remove();
    cover = null;
    app.inert = false;
    lifted();
  }

  function watch() {
    clearTimeout(timer);
    timer = setTimeout(look, BEAT);
  }

  async function look() {
    const told = await asked();
    const next = answered(told, { version: state.version, covered: Boolean(cover) });
    if (next === "again") return again();
    if (next === "cover") covering();
    if (!told.problem) state.updating = told.updating;
    if (next === "lift") uncover();
    show();
  }

  function show() {
    const phase = state.updating?.phase || "";
    if (phase === "installing") covering();
    if (phase === "waiting" && !cover) strip(state.updating.waiting);
    else unstrip();
    hold(Boolean(phase));
    if (phase || cover) watch();
    else clearTimeout(timer);
  }

  return { show, covered: () => Boolean(cover) };
}
