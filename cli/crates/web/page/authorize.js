import { el, logo, post } from "./dom.js";
import { speaking } from "./language.js";

export const asksAccess = (path) => path === "/own/authorize";

export function picked(boxes) {
  return boxes.filter((box) => box.checked).map((box) => box.value).join(" ");
}

function choice(words, scope) {
  const box = el("input", { type: "checkbox", id: `scope-${scope}`, value: scope, checked: true, "aria-describedby": `about-${scope}` });
  const said = el("span", {}, el("label", { for: box.id }, words[`scope${scope}`]), el("small", { id: `about-${scope}` }, words[`scope${scope}about`]));
  return [box, el("li", {}, box, said)];
}

function squadField(words, squads) {
  if (!squads.length) return null;
  const options = [el("option", { value: "" }, words.allsquads), ...squads.map((each) => el("option", { value: each.id }, each.name))];
  return el("select", { id: "squad", "aria-label": words.squad }, options);
}

function badge(name) {
  return el("span", { class: "initial", "aria-hidden": true }, name.charAt(0).toUpperCase());
}

export async function permitting(me, again) {
  const { words, brand } = me;
  const root = document.getElementById("app");
  const shown = (...children) => root.replaceChildren(el("div", { class: "enter grant" }, children), speaking(me, again));
  const query = location.search.slice(1);
  const answer = await fetch(`/api/oauth/ask?${query}`).catch(() => null);
  if (answer?.status === 401) return again();
  if (!answer?.ok) return shown(logo(), el("h1", {}, words.granttitle.replace("{0}", "MCP").replace("{1}", brand)), el("p", { class: "about", role: "alert" }, answer ? words.grantbad : words.lost));
  const { client, place, scopes, squads, cancel } = await answer.json();
  const named = (text) => text.replace("{0}", client).replace("{1}", brand);
  const made = scopes.map((scope) => choice(words, scope));
  const boxes = made.map(([box]) => box);
  const squad = squadField(words, squads);
  const problem = el("p", { class: "reason", role: "alert" });
  const allow = el("button", { class: "main strong" }, words.approve);
  const ready = () => {
    allow.disabled = !picked(boxes);
  };
  boxes.forEach((box) => box.addEventListener("change", ready));
  const onsubmit = async (event) => {
    event.preventDefault();
    problem.textContent = "";
    allow.disabled = true;
    const told = await post("/api/oauth/approve", { query, scopes: picked(boxes), squad: squad?.value ?? "" }).catch(() => null);
    if (told?.ok) return location.replace((await told.json()).to);
    if (told?.status === 401) return again();
    ready();
    problem.textContent = told ? words.grantbad : words.lost;
  };
  shown(
    el("div", { class: "pair" }, logo(), badge(client)),
    el("h1", {}, named(words.granttitle)),
    el("p", { class: "about" }, words.grantabout.replace("{0}", client).replace("{1}", me.name)),
    el("p", { class: "about" }, words.grantplace.replace("{}", place)),
    el(
      "form",
      { onsubmit },
      squad,
      el("fieldset", {}, el("legend", {}, named(words.grantwhat)), el("ul", {}, made.map(([, row]) => row))),
      problem,
      el("button", { class: "plain", type: "button", onclick: () => location.replace(cancel) }, words.cancel),
      allow,
    ),
  );
}
