import { createRun } from "./accountrun.js";
import { doingOf, hubRow, joined, lineFor, offersOf, rowsOf, sought, thinkers, usersOf } from "./accountview.js";
import { accountDetail, accountRow, markFor } from "./accountrows.js";
import { state } from "./app.js";
import { commitAuthor } from "./author.js";
import { ownNotes } from "./connect.js";
import { h, icon, replace } from "./dom.js";
import { githubSession } from "./hub.js";
import { accountsIn } from "./pulse.js";
import { broken, pageHead, repaint, savedMark, scope, unfolding, waitingLines } from "./setkit.js";
import { t } from "./words.js";

const SURE = 4000;
const LATE = 200;

export function mountAccounts(box, ctx) {
  const manages = Boolean(state.may.manage);
  const owns = Boolean(state.allowed.own);
  const list = h("div.acc-list");
  const adder = h("div.acc-add");
  const search = h("input", { type: "search", placeholder: t("Which service?"), "aria-label": t("Which service?"), oninput: () => paintAdder(), onkeydown: (event) => event.key === "Escape" && (event.preventDefault(), shut()) });
  const runs = {
    own: owns ? createRun({ server: false, changed: paint, closed: refocus, finished: (made) => settled("own", made) }) : null,
    server: manages ? createRun({ server: true, changed: paint, closed: refocus, finished: (made) => settled("server", made) }) : null,
  };
  let server = null;
  let partial = false;
  let asked = 0;
  let problem = "";
  let hub = null;
  let opened = "";
  let sure = "";
  let timer = 0;
  let picking = false;
  let whose = owns ? "own" : "server";
  let gone = false;
  let late = false;
  let act = ctx.act;

  const may = () => ({ tools: owns ? Boolean(state.allowed.tools) : manages });
  const hubbed = () => may().tools;
  const found = () => (whose === "server" && owns ? server : ctx.pulse.of("accounts").value);
  const everyone = () => (owns ? server : ctx.pulse.of("accounts").value);
  const running = () => Boolean(runs.own?.running() || runs.server?.running());
  const saved = savedMark();
  const author = commitAuthor({ ask: ctx.ask, learned: (now) => ((hub = now), saved.say()), left: () => late && setTimeout(paint, LATE) });
  const session = hubbed() ? githubSession((now) => ((hub = now), author.learn(now.author), paint())) : null;

  async function loadServer(fresh) {
    if (!manages || (!owns && !fresh)) return;
    const ticket = (asked += 1);
    const last = () => !gone && ticket === asked;
    const show = (listed) => last() && ((server = listed), (partial = true), paint());
    const known = owns ? !partial && server : ctx.pulse.of("accounts").value;
    const told = await accountsIn(fresh ? ["of=server", "fresh=1"] : ["of=server"], known, show);
    if (!last()) return;
    problem = told.problem || "";
    server = told.value || server;
    partial = false;
    if (told.value && !told.problem && !owns) ctx.pulse.learn("accounts", told.value);
    paint();
  }

  function settled(who, made) {
    if (made) {
      opened = `${who}:${made.includes(":") ? made : `tool:${made}`}`;
      picking = false;
    }
    if (who === "server") loadServer(true);
    if (owns) ctx.pulse.load("accounts");
    paint();
    refocus();
  }

  function refocus() {
    if (document.activeElement !== document.body) return;
    const row = opened && list.querySelector(`[data-keep="${CSS.escape(opened)}"]`);
    (row || (picking ? search : adder.querySelector(".btn")))?.focus({ preventScroll: true });
  }

  function connect(each, who = each.kind === "ai" ? "server" : whose) {
    if (each.kind === "hub") return (picking = false), (opened = "hub"), session.run("connect");
    runs[who].begin(lineFor(each, "on"), { title: t("Connect {}", each.name), mark: () => markFor(each), makes: `${each.kind}:${each.id}` });
  }

  function leave(row) {
    clearTimeout(timer);
    if (sure !== row.key) {
      sure = row.key;
      timer = setTimeout(() => ((sure = ""), paint()), SURE);
      return paint();
    }
    sure = "";
    opened = "";
    if (row.kind === "hub") return session.run("disconnect");
    runs[row.who].begin(lineFor(row, "off"));
  }

  const parts = (key) => [...list.querySelectorAll("[data-keep]")].filter((each) => each.dataset.keep === key).flatMap((each) => [...each.parentNode.querySelectorAll(".set-fold")]);

  async function open(row) {
    const shuts = opened === row.key;
    const going = opened ? parts(opened).map((each) => unfolding(each, false)).filter(Boolean) : [];
    if (going.length) await Promise.all(going);
    opened = shuts ? "" : row.key;
    sure = "";
    paint();
    if (!shuts) parts(row.key).forEach((each) => unfolding(each));
  }

  function shut() {
    picking = false;
    search.value = "";
    paintAdder();
    adder.querySelector(".btn")?.focus({ preventScroll: true });
  }

  function start() {
    picking = true;
    paintAdder();
    search.focus({ preventScroll: true });
    adder.scrollIntoView({ block: "nearest" });
  }

  function rows() {
    const own = owns ? ctx.pulse.of("accounts").value : null;
    const shared = owns ? server : ctx.pulse.of("accounts").value;
    const github = session ? hubRow(hub, owns) : null;
    const all = rowsOf({ own, server: shared });
    return github ? [...all.filter((each) => each.kind === "ai"), github, ...all.filter((each) => each.kind !== "ai")] : all;
  }

  function detail(row, all) {
    const can = row.kind === "hub" ? { off: hub.connected && hub.from === "own", use: hub.connected && hub.from !== "own" && hub.own } : doingOf(row, all, { manages, owns, may: may() });
    const does = {
      busy: running(),
      sure: sure === row.key,
      uses: usersOf(row, state.cards, state.me?.id),
      off: () => leave(row),
      use: () => (row.kind === "hub" ? session.run("use") : connect(row, "own")),
      share: () => connect(row, "server"),
      again: () => connect(row, row.who),
      cancel: () => session.run("cancel"),
      retry: () => session.run("connect"),
      author: author.element,
    };
    return accountDetail(row, can, does);
  }

  function item(group, all) {
    const row = group.find((each) => each.key === opened) || group[0];
    const on = opened === row.key || Boolean(row.hub?.pending);
    const inside = group.map((each) => [group.length > 1 ? h("h3.acc-whose", {}, each.who === "own" ? t("Only me") : t("Everyone")) : null, detail(each, all)]);
    return h("li.set-item", {}, accountRow(row, on, () => open(row), owns, group.map((each) => each.who)), on ? h("div.set-fold", {}, inside) : null);
  }

  function paintList() {
    late = author.writing();
    if (late) return;
    const told = ctx.pulse.of("accounts");
    if (!told.value) return replace(list, told.problem ? broken(told.problem, () => ctx.pulse.load("accounts")) : waitingLines(3));
    const all = rows();
    const part = (name, some) => (some.length ? [h("h2.set-part", {}, name), h("ul.set-list", {}, joined(some).map((group) => item(group, all)))] : null);
    const none = all.length ? null : h("p.set-quiet", {}, t("None connected"));
    const failed = [told.problem ? broken(told.problem, () => ctx.pulse.load("accounts")) : null, problem ? broken(problem, () => loadServer(true)) : null];
    repaint(list, () => replace(list, part(t("AI models"), all.filter((each) => each.kind === "ai")), part(t("Tools"), all.filter((each) => each.kind !== "ai")), none, failed));
  }

  function offer(each) {
    const pick = () => (each.kind === "mcp" ? addServer() : connect(each));
    return h("li", {}, h("button", { type: "button", disabled: running(), "data-keep": `offer:${each.id}`, onclick: pick }, h("span.set-tile", {}, markFor(each)), h("span", {}, each.name)));
  }

  function addServer() {
    const element = runs[whose].addServer(() => (paintAdder(), search.focus()));
    replace(adder, h("div.acc-find", {}, element));
  }

  function offers() {
    if (!found()) return waitingLines(4);
    const allowed = whose === "server" ? { tools: true } : may();
    const covered = session && whose === (owns ? "own" : "server");
    const free = !hub?.pending && !(hub?.connected && hub.from === "own");
    const all = offersOf(found(), whose, allowed, covered ? free : undefined);
    const tools = all.tools.map((each) => (each.kind === "mcp" ? { ...each, name: t("MCP server") } : each));
    const part = (name, some) => (some.length ? [h("h3", {}, name), h("ul", {}, some.map(offer))] : null);
    const ai = manages && everyone() ? thinkers(everyone()) : [];
    const shown = [part(t("AI models"), sought(ai, search.value)), part(t("Tools"), sought(tools, search.value))];
    return shown.some(Boolean) ? shown : h("p.set-quiet", {}, t("No matches"));
  }

  function notes() {
    return ownNotes(state.allowed).map((each) => h("p.set-quiet", {}, each));
  }

  function whom() {
    if (!owns || !manages) return null;
    const options = [{ id: "own", name: t("Only me"), off: !may().tools }, { id: "server", name: t("Everyone") }];
    return scope({ label: t("Who may use it"), options, on: whose, choose: (id) => ((whose = id), paintAdder()) });
  }

  function paintAdder() {
    if (runs.own?.adding() || runs.server?.adding()) return;
    if (!ctx.pulse.of("accounts").value) return replace(adder);
    if (owns && !manages && !may().tools) return replace(adder, notes());
    if (owns && manages && !may().tools) whose = "server";
    repaint(adder, () => {
      if (!picking) return replace(adder, h("button.btn", { type: "button", "data-keep": "add", onclick: start }, icon("plus"), t("Connect account")));
      const close = h("button.icon-btn", { type: "button", "aria-label": t("Close"), "data-tip": t("Close"), "data-keys": t("Esc"), onclick: shut }, icon("x"));
      replace(adder, h("div.acc-find", {}, h("div.acc-search", {}, icon("search"), search, whom(), close), h("div.acc-offers", {}, offers(), whose === "own" ? notes() : null)));
    });
  }

  function intend() {
    if (!act || !found()) return;
    const wanted = act;
    act = "";
    if (wanted === "add") return start();
    const row = rows().find((each) => each.kind === "ai" && [`again:${each.id}`, `connect:${each.id}`].includes(wanted));
    const fresh = !row && manages && (found().accounts || []).find((each) => wanted === `connect:${each.id}`);
    if (fresh) return connect({ kind: "ai", id: fresh.id, name: fresh.label });
    if (!row) return;
    opened = row.key;
    paintList();
    connect(row, row.who);
  }

  function paint() {
    if (gone) return;
    paintList();
    paintAdder();
    intend();
  }

  replace(box, pageHead(t("Accounts"), ctx.back, saved.element), list, adder);
  paint();
  loadServer(false);
  const quiet = ctx.pulse.hear((name) => name === "accounts" && paint());
  return {
    update: () => {
      runs.own?.follow();
      runs.server?.follow();
    },
    destroy: () => {
      gone = true;
      clearTimeout(timer);
      quiet();
      session?.stop();
      runs.own?.destroy();
      runs.server?.destroy();
    },
  };
}
