import { h, icon, replace } from "./dom.js";
import { brand } from "./brand.js";
import { saved } from "./saving.js";
import { broken, pageHead, repaint, waitingLines } from "./setkit.js";
import { spoke, t } from "./words.js";

const ROOT = "/api/browser";
const PAGE = "chrome://extensions";
const SOON = 2000;
const LATER = 10000;

export function chromeRows(now, guiding) {
  if (!now.allowed) return { off: true, rows: [], actions: [] };
  const rows = now.browsers.map((each) => ({ name: each.name, on: true, outdated: each.outdated }));
  if (now.paused) return { rows: [{ name: "Chrome", on: false }], actions: ["reconnect"] };
  if (!rows.length) return { rows: [{ name: "Chrome", on: false }], actions: guiding ? [] : ["install"] };
  return { rows, actions: rows.some((each) => each.outdated) && !guiding ? ["update", "disconnect"] : ["disconnect"] };
}

export function chromeGuide(guiding, now) {
  if (guiding === "update") return [{ name: t("Unzip the downloaded file over the extension's folder") }, { name: t("Open the extensions page"), copy: PAGE }, { name: t("Click the extension's reload button") }];
  if (guiding !== "install") return [];
  return [
    { name: t("Unzip the downloaded file") },
    { name: t("Open the extensions page"), copy: PAGE },
    { name: t("Turn on Developer mode") },
    { name: t("Click Load unpacked and choose the unzipped folder"), ...(now.folder ? { note: t("On this computer"), copy: now.folder } : {}) },
  ];
}

export function guidingNow(guiding, now) {
  const there = now.browsers?.length > 0;
  if (guiding === "install" && there) return "";
  if (guiding === "update" && there && !now.browsers.some((each) => each.outdated)) return "";
  return guiding;
}

function copied(text, toast) {
  navigator.clipboard?.writeText(text).then(() => toast(t("Copied"))).catch(() => {});
}

function step(each, index, toast) {
  const copy = each.copy ? h("div.cn-in", {}, h("code.chrome-path", {}, each.copy), h("button.btn", { type: "button", onclick: () => copied(each.copy, toast) }, icon("copy"), t("Copy"))) : null;
  return h("li.cn-step.now", {}, h("span.cn-n", {}, String(index + 1)), h("div.cn-body", {}, h("p.cn-name", {}, each.name), each.note ? h("p.set-quiet", {}, each.note) : null, copy));
}

export function mountChrome(box, ctx) {
  const { ask, toast, pulse } = ctx;
  const body = h("div", { "aria-live": "polite" });
  let guiding = "";
  let busy = false;
  let timer = 0;
  let gone = false;
  let drawn = "";
  let act = ctx.act;

  async function download(kind) {
    const answer = await fetch(spoke(`${ROOT}/extension`), { method: "POST" }).catch(() => null);
    if (!answer?.ok) {
      const told = await answer?.json().catch(() => null);
      return toast(told?.error || t("The extension could not be downloaded; try again"), true);
    }
    saved(await answer.blob(), `${brand.name}-extension.zip`);
    guiding = kind;
    await learn(ask("GET", ROOT));
  }

  async function learn(asked) {
    const told = await asked;
    if (told) pulse.learn("chrome", told);
  }

  async function run(action) {
    if (busy) return;
    busy = true;
    paint();
    if (action === "install" || action === "update") await download(action);
    else await learn(ask("POST", `${ROOT}/${action}`));
    busy = false;
    if (gone) return;
    paint();
    wait();
  }

  function button(action, look = "") {
    const label = { install: t("Install extension"), update: t("Update"), disconnect: t("Disconnect"), reconnect: t("Reconnect") }[action];
    return h(`button.btn${look}`, { type: "button", disabled: busy, "data-keep": action, onclick: () => run(action) }, label);
  }

  function guide(now) {
    const steps = chromeGuide(guiding, now);
    return steps.length ? h("ol.cn-steps", {}, steps.map((each, at) => step(each, at, toast))) : null;
  }

  function facts() {
    const line = (glyphed, lead, small) => h("li.set-item", {}, h("div.set-line", {}, icon(glyphed), h("span.set-two", {}, h("strong", {}, lead), h("small", {}, small))));
    return h("ul.set-list.web-facts", {}, line("check", t("Sees"), t("The tabs it opens, signed in as you")), line("x", t("Never touches"), t("Your other tabs")));
  }

  function blank(now, actions) {
    const name = guiding ? t("Waiting for the extension") : now.paused ? t("Chrome disconnected") : t("{} can use your Chrome", brand.title);
    return h("div.web-blank", {}, h("div.web-lead", {}, icon("globe"), h("h2", {}, name), actions.map((each) => button(each, ".solid"))), guide(now));
  }

  function connected(rows, actions, now) {
    const line = (row) => h("li.set-item", {}, h("div.set-line", {}, h("span.set-tile", {}, icon("globe")), h("span.set-two", {}, h("strong", {}, row.name), h("small", {}, row.outdated ? t("Update available") : t("Connected")))));
    const doing = actions.map((each) => button(each, each === "disconnect" ? ".ghost" : ""));
    return [h("ul.set-list", {}, rows.map(line)), h("div.set-doing.web-doing", {}, doing), guide(now)];
  }

  function paint() {
    const { value: now, problem } = pulse.of("chrome");
    if (!now) return replace(body, problem ? broken(problem, () => pulse.load("chrome")) : waitingLines(2));
    if (guidingNow(guiding, now) !== guiding) guiding = "";
    const shape = JSON.stringify([now, guiding, busy]);
    if (shape === drawn) return;
    drawn = shape;
    const { off, rows, actions } = chromeRows(now, guiding);
    if (off) return replace(body, h("p.set-quiet", {}, t("Off on this server")));
    repaint(body, () => replace(body, rows.some((each) => each.on) ? connected(rows, actions, now) : blank(now, actions), facts()));
    if (act && actions.includes(act)) run(act);
    act = "";
  }

  function wait() {
    clearTimeout(timer);
    if (!gone) timer = setTimeout(look, guiding ? SOON : LATER);
  }

  async function look() {
    if (!busy && !document.hidden) {
      const told = await fetch(spoke(ROOT)).then((answer) => (answer.ok ? answer.json() : null)).catch(() => null);
      if (gone) return;
      if (told && !busy) pulse.learn("chrome", told);
    }
    wait();
  }

  replace(box, pageHead(t("Browser"), ctx.back), body);
  paint();
  wait();
  const quiet = pulse.hear((name) => name === "chrome" && paint());
  return {
    destroy: () => {
      gone = true;
      quiet();
      clearTimeout(timer);
    },
  };
}
