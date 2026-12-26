import { createRun } from "./accountrun.js";
import { accountRow, markFor, menuOf, signing } from "./accountrows.js";
import { doingOf, hubRow, joined, lineFor, offersOf, rowsOf, sought, thinkers, usersOf } from "./accountview.js";
import { state } from "./app.js";
import { commitAuthor } from "./author.js";
import { openBox } from "./box.js";
import { ownNotes } from "./connect.js";
import { h, icon, replace } from "./dom.js";
import { githubSession } from "./hub.js";
import { accountsIn } from "./pulse.js";
import { broken, pageHead, repaint, savedMark, waitingLines } from "./setkit.js";
import { approved, mineOf, onlyReads } from "./toolasks.js";
import { request, requestForm, requestRow } from "./toolrequest.js";
import { t } from "./words.js";

const LATE = 200;

export function mountAccounts(box, ctx) {
  const manages = Boolean(state.may.manage);
  const owns = Boolean(state.allowed.own);
  const whose = manages ? "server" : "own";
  const list = h("div.acc-list");
  const runs = {
    own: owns ? createRun({ server: false, changed: paint, closed: refocus, finished: (made) => settled("own", made) }) : null,
    server: manages ? createRun({ server: true, changed: paint, closed: refocus, finished: (made) => settled("server", made) }) : null,
  };
  let server = null;
  let partial = false;
  let asked = 0;
  let problem = "";
  let hub = null;
  let authoring = false;
  let picker = null;
  let last = "";
  let gone = false;
  let late = false;
  let act = ctx.act;
  let asksSeen;

  const may = () => ({ tools: owns ? Boolean(state.allowed.tools) : manages });
  const everyone = () => (owns ? server : ctx.pulse.of("accounts").value);
  const found = () => (manages ? everyone() : ctx.pulse.of("accounts").value);
  const running = () => Boolean(runs.own?.running() || runs.server?.running());
  const saved = savedMark();
  const author = commitAuthor({ ask: ctx.ask, learned: (now) => ((hub = now), saved.say()), left: () => late && setTimeout(paint, LATE) });
  const session = may().tools ? githubSession((now) => ((hub = now), author.learn(now.author), paint())) : null;

  async function loadServer(fresh) {
    if (!manages || (!owns && !fresh)) return;
    const ticket = (asked += 1);
    const newest = () => !gone && ticket === asked;
    const show = (listed) => newest() && ((server = listed), (partial = true), paint());
    const known = owns ? !partial && server : ctx.pulse.of("accounts").value;
    const told = await accountsIn(fresh ? ["of=server", "fresh=1"] : ["of=server"], known, show);
    if (!newest()) return;
    problem = told.problem || "";
    server = told.value || server;
    partial = false;
    if (told.value && !told.problem && !owns) ctx.pulse.learn("accounts", told.value);
    paint();
  }

  function settled(who, made) {
    if (made) {
      last = `${who}:${made.includes(":") ? made : `tool:${made}`}`;
      picker?.close();
    }
    if (who === "server") loadServer(true);
    if (owns) ctx.pulse.load("accounts");
    paint();
    refocus();
  }

  function refocus() {
    if (document.activeElement !== document.body) return;
    const row = last && list.querySelector(`[data-keep="${CSS.escape(last)}"]`);
    (row || list.querySelector("[data-keep]"))?.focus({ preventScroll: true });
  }

  function connect(each, who = each.kind === "ai" ? "server" : whose) {
    picker?.close();
    if (each.kind === "hub") return session.run("connect");
    if (asks(each.id)) return asking(each.id);
    runs[who].begin(lineFor(each, "on"), { title: t("Connect {}", each.name), mark: () => markFor(each), makes: `${each.kind}:${each.id}` });
  }

  const asks = (tool) => !manages && !approved(state.allowed, tool);

  async function asking(tool, url = "") {
    await request(tool, url);
    paint();
  }

  function requests() {
    if (manages || !owns) return [];
    const known = found()?.catalog || [];
    return mineOf(state.allowed, ctx.pulse.of("accounts").value).map((ask) => {
      const service = known.find((each) => each.name === ask.tool);
      const open = () => (ask.url ? addServer(ask.url) : connect({ kind: "tool", id: ask.tool, name: ask.label, service }));
      return requestRow(ask, service, { busy: running(), connect: open, again: () => asking(ask.tool, ask.url) });
    });
  }

  function addServer(address) {
    picker = openBox(t("Connect tool"), () => (picker = null));
    picker.show(runs[whose].addServer(() => picker?.close(), address));
  }

  function rows() {
    const own = owns ? ctx.pulse.of("accounts").value : null;
    const github = session ? hubRow(hub, owns) : null;
    const all = rowsOf({ own, server: everyone() });
    return github ? [...all.filter((each) => each.kind === "ai"), github, ...all.filter((each) => each.kind !== "ai")] : all;
  }

  function choices(row, all) {
    if (row.kind === "hub") {
      const own = hub.connected && hub.from === "own";
      const can = { off: own, use: hub.connected && !own && hub.own, author: Boolean(hub.author) };
      return menuOf(row, can, { off: () => session.run("disconnect"), use: () => session.run("use"), author: () => ((authoring = !authoring), paint()) });
    }
    const limited = !manages && row.who === "own" ? onlyReads(state.allowed, row.id) : null;
    const does = {
      more: () => asking(row.id, limited.url),
      uses: usersOf(row, state.cards, state.me?.id),
      off: () => runs[row.who].begin(lineFor(row, "off")),
      use: () => connect(row, "own"),
      share: () => connect(row, "server"),
      again: () => connect(row, row.who),
    };
    return running() ? [] : menuOf(row, { ...doingOf(row, all, { manages, owns, may: may() }), more: Boolean(limited) }, does);
  }

  function below(row) {
    if (row.hub?.pending) return signing(row.hub.pending, { cancel: () => session.run("cancel"), retry: () => session.run("connect") });
    return row.kind === "hub" && authoring && row.hub.author ? h("div.set-detail", {}, author.element) : null;
  }

  function item(group, all) {
    const named = (each) => (group.length < 2 ? undefined : each.who === "own" ? t("Only me") : t("Everyone"));
    return h("li.set-item", {}, accountRow(group, group.map((each) => ({ label: named(each), items: choices(each, all) }))), below(group[0]));
  }

  function part(name, some, all, button, waits = []) {
    if (!some.length && !button && !waits.length) return null;
    return h("section", { "aria-label": name }, h("div.set-title", {}, h("h2.set-part", {}, name), button), some.length || waits.length ? h("ul.set-list", {}, joined(some).map((group) => item(group, all)), waits) : h("p.set-quiet", {}, t("None connected")));
  }

  const adds = (name, keep, offered) => h("button.btn", { type: "button", "data-keep": keep, disabled: running(), onclick: () => pick(name, offered) }, icon("plus"), name);

  function paint() {
    if (gone) return;
    asksSeen = JSON.stringify(state.allowed.asks);
    late = author.writing();
    if (late) return;
    const told = ctx.pulse.of("accounts");
    if (!told.value) return replace(list, told.problem ? broken(told.problem, () => ctx.pulse.load("accounts")) : waitingLines(3));
    const all = rows();
    const ai = manages ? adds(t("Connect provider"), "add:ai", providers) : null;
    const tool = may().tools ? adds(t("Connect tool"), "add:tool", tools) : null;
    const failed = [told.problem ? broken(told.problem, () => ctx.pulse.load("accounts")) : null, problem ? broken(problem, () => loadServer(true)) : null];
    const notes = manages ? null : ownNotes(state.allowed).map((each) => h("p.set-quiet", {}, each));
    repaint(list, () => replace(list, part(t("AI models"), all.filter((each) => each.kind === "ai"), all, ai), part(t("Tools"), all.filter((each) => each.kind !== "ai"), all, tool, requests()), failed, notes));
    intend();
  }

  const providers = () => (everyone() ? thinkers(everyone()) : null);

  function tools() {
    if (!found()) return null;
    const free = !hub?.pending && !(hub?.connected && hub.from === "own");
    return offersOf(found(), whose, { tools: true }, session ? free : undefined).tools.map((each) => (each.kind === "mcp" ? { ...each, name: t("MCP server") } : each));
  }

  function pick(title, offered) {
    picker = openBox(title, () => (picker = null));
    const box = picker;
    const search = h("input.input", { type: "search", placeholder: t("Search…"), "aria-label": t("Search…"), autocomplete: "off", oninput: fill });
    const grid = h("ul.acc-grid");

    function choose(each) {
      if (each.kind !== "mcp") return connect(each);
      if (!manages) return box.show(requestForm(() => (box.close(), paint())));
      box.show(runs[whose].addServer(() => box.show(search, grid)));
    }

    function fill() {
      const all = offered();
      const some = all && sought(all, search.value);
      const offer = (each) => h("li", {}, h("button", { type: "button", onclick: () => choose(each) }, h("span.set-tile", {}, markFor(each)), h("span", {}, each.name)));
      replace(grid, !all ? waitingLines(3) : some.length ? some.map(offer) : h("p.set-quiet", {}, t("No matches")));
    }

    fill();
    box.show(search, grid);
  }

  function intend() {
    if (!act || !found()) return;
    const wanted = act;
    act = "";
    if (wanted === "add") return manages ? pick(t("Connect provider"), providers) : undefined;
    const id = wanted.split(":")[1];
    const row = rows().find((each) => each.kind === "ai" && each.id === id);
    const fresh = !row && manages && (found().accounts || []).find((each) => each.id === id);
    if (row) connect(row, row.who);
    else if (fresh) connect({ kind: "ai", id: fresh.id, name: fresh.label });
  }

  replace(box, pageHead(t("Accounts"), ctx.back, saved.element), list);
  paint();
  loadServer(false);
  const quiet = ctx.pulse.hear((name) => name === "accounts" && paint());
  return {
    update: () => {
      const now = JSON.stringify(state.allowed.asks);
      if (now !== asksSeen) paint();
      runs.own?.follow();
      runs.server?.follow();
    },
    destroy: () => {
      gone = true;
      quiet();
      picker?.close();
      session?.stop();
      runs.own?.destroy();
      runs.server?.destroy();
    },
  };
}
