import { state } from "./app.js";
import { avatar } from "./avatar.js";
import { actText } from "./auditview.js";
import { h, icon, replace } from "./dom.js";
import { clockOf } from "./figures.js";
import { connectedOf, hush, todosNow } from "./homeview.js";
import { logo, markOf, plug } from "./logos.js";
import { roleName } from "./people.js";
import { shownOf, shortOf, inOrder } from "./providers.js";
import { broken, meter, pageHead, repaint, shareOf, waitingLines } from "./setkit.js";
import { many, t } from "./words.js";

const PEOPLE = 6;
const ACTS = 4;

export function mountHome(box, ctx) {
  const head = h("div");
  const todo = h("div", { "aria-live": "polite" });
  const accounts = glance("accounts", t("Accounts"));
  const people = glance("people", t("People"));
  const acts = glance("activity", t("Activity"), ".wide");
  let gone = false;

  function glance(page, name, look = "") {
    const body = h("div.home-body", {}, waitingLines(3));
    const count = h("small");
    const go = h("button.home-go", { type: "button", onclick: () => ctx.visit(page) }, name, count, icon("right"));
    return { element: h(`section${look}`, { "aria-label": name }, go, body), body, count };
  }

  function drop(each) {
    hush(each.id);
    paint();
  }

  function row(each, index) {
    return h(
      "li",
      {},
      h("span.home-mark", {}, icon(each.icon)),
      h("span.set-two", {}, h("strong", {}, each.name), each.note ? h("small", {}, each.note) : null),
      h(`button.btn${index ? "" : ".solid"}`, { type: "button", "data-keep": `do:${each.id}`, onclick: () => ctx.visit(each.page, each.does) }, each.act),
      each.stays ? null : h("button.icon-btn", { type: "button", "aria-label": `${t("Not now")}: ${each.name}`, "data-tip": t("Not now"), "data-keep": `hush:${each.id}`, onclick: () => drop(each) }, icon("x")),
    );
  }

  function paintTodo() {
    const all = todosNow(ctx.pulse, state);
    const settled = ctx.pulse.settled();
    const sure = settled && !["keys", "chrome", "accounts"].some((name) => ctx.pulse.of(name).problem);
    replace(head, pageHead(t("Overview"), ctx.back));
    repaint(todo, () => replace(todo, settled ? null : h("div.home-wait", {}, waitingLines(1)), all.length ? [h("h2.set-part", {}, many("{} thing to solve", "{} things to solve", all.length)), h("ul.home-todo", {}, all.map(row))] : sure ? h("p.home-calm", {}, icon("check"), t("Nothing to solve")) : null));
  }

  function usage(account) {
    const shown = shownOf(account.windows);
    const bars = shown.map((each) => h("div.set-use", {}, h("span", {}, shortOf(each)), meter(each.used), h("em", {}, `${shareOf(each.used)}%`)));
    const quiet = account.reading ? t("Loading…") : account.plan;
    return h("div.home-ai", { role: "group", "aria-label": account.label }, h("span.set-tile", {}, logo(account.id)), h("div", {}, h("strong", {}, account.label), account.error ? h("p.set-problem", {}, account.error) : bars.length ? bars : quiet ? h("p.set-quiet", {}, quiet) : null));
  }

  function paintAccounts() {
    const told = ctx.pulse.of("accounts");
    const failed = told.problem ? broken(told.problem, () => ctx.pulse.load("accounts")) : null;
    if (!told.value) return failed ? replace(accounts.body, failed) : undefined;
    const { ai, tools } = connectedOf(told.value);
    const named = (tool) => (told.value.catalog || []).find((each) => each.name === tool.name);
    const marks = tools.map((tool) => h("span.set-tile", { role: "img", "aria-label": named(tool)?.label || tool.name, "data-tip": named(tool)?.label || tool.name }, named(tool) ? markOf(named(tool)) : plug()));
    replace(accounts.body, inOrder(ai).map(usage), marks.length ? h("div.home-tools", {}, marks) : null, ai.length || tools.length ? null : h("p.set-quiet", {}, t("None connected")), failed);
  }

  function paint(name) {
    paintTodo();
    if (state.may.drive && (!name || name === "accounts")) paintAccounts();
  }

  async function fill(where, path, draw) {
    replace(where.body, waitingLines(3));
    const told = await ctx.api("GET", path).then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (gone) return;
    replace(where.body, told.problem ? broken(told.problem, () => fill(where, path, draw)) : draw(told.value));
  }

  function team({ people: all }) {
    const active = all.filter((each) => each.active !== false);
    people.count.textContent = String(active.length);
    return active.slice(0, PEOPLE).map((each) => h("div.home-who", {}, avatar({ id: each.id, name: each.shown || each.name, photo: each.photo || "" }, { tag: "span.us-face" }), h("span", {}, each.shown || each.name), h("small", {}, each.role ? roleName(each.role) : t("Company account"))));
  }

  function latest({ lines }) {
    if (!lines.length) return h("p.set-quiet", {}, t("Nothing recorded yet"));
    return lines.slice(0, ACTS).map((each) => h("div.home-act", {}, h("time", {}, clockOf(each.at)), h("span", {}, actText(each, ctx.known))));
  }

  replace(box, h("div.home", {}, head, todo, h("div.home-glance", {}, state.may.drive ? accounts.element : null, state.may.manage ? [people.element, acts.element] : null)));
  paint();
  if (state.may.manage) {
    fill(people, "/api/people", team);
    fill(acts, "/api/audit?q=&by=people", latest);
  }
  const quiet = ctx.pulse.hear(paint);
  return { destroy: () => ((gone = true), quiet()) };
}
