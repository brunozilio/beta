import { el, logo, post } from "./dom.js";
import { speaking } from "./language.js";

export const NEXT = "next";

const LOCAL = ["localhost", "127.0.0.1"];

export const asked = () => location.pathname === "/own/connect";

export function remember() {
  if (asked()) sessionStorage.setItem(NEXT, location.pathname + location.search);
}

function destination(given) {
  try {
    const url = new URL(given.get("redirect"));
    return url.protocol === "http:" && LOCAL.includes(url.hostname) && url.port && !url.username ? url : null;
  } catch {
    return null;
  }
}

export function approving(me, again) {
  sessionStorage.removeItem(NEXT);
  const { words, name } = me;
  const given = new URLSearchParams(location.search);
  const to = destination(given);
  const [state, challenge] = [given.get("state"), given.get("challenge")];
  const shown = (...children) => document.getElementById("app").replaceChildren(el("div", { class: "enter" }, logo(), children), speaking(me, again));
  if (!to || !state || !challenge) return shown(el("h1", {}, words.connecttitle), el("p", { class: "about" }, words.connectbad));
  const device = (given.get("device") || to.hostname).slice(0, 64);
  const problem = el("p", { class: "reason", role: "alert" });
  const go = (pairs) => {
    to.search = new URLSearchParams({ ...pairs, state });
    location.replace(to);
  };
  const allow = el("button", { class: "main" }, words.connect);
  const onsubmit = async (event) => {
    event.preventDefault();
    problem.textContent = "";
    allow.disabled = true;
    const answer = await post("/api/connect", { challenge }).catch(() => null);
    allow.disabled = false;
    if (answer?.ok) return go({ code: (await answer.json()).code });
    if (answer?.status === 401) return again();
    problem.textContent = answer === null ? words.lost : words.connectbad;
  };
  const other = async () => {
    await post("/api/leave");
    again();
  };
  shown(
    el("h1", {}, words.connecttitle),
    el("p", { class: "who" }, el("span", { class: "initial", "aria-hidden": true }, name.charAt(0).toUpperCase()), el("span", { class: "named" }, `${name} · ${device}`)),
    el("p", { class: "about asked" }, words.connectabout),
    el("form", { onsubmit }, problem, allow),
    el("button", { class: "link", type: "button", onclick: () => go({ error: "cancelled" }) }, words.cancel),
    el("button", { class: "link", type: "button", onclick: other }, words.other),
  );
  allow.focus();
}
