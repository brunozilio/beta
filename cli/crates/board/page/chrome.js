import { h, icon, replace } from "./dom.js";
import { brand } from "./brand.js";
import { sectionHead, stateOf } from "./connect.js";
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
    { name: t("Click Load unpacked and choose the unzipped folder"), ...(now.folder ? { note: t("On this computer, this folder works too"), copy: now.folder } : {}) },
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

function saved(blob) {
  const url = URL.createObjectURL(blob);
  const link = h("a", { href: url, download: `${brand.name}-extension.zip` });
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), LATER);
}

export function mountChrome(body, { ask, toast }) {
  let now = null;
  let guiding = "";
  let busy = false;
  let timer = 0;
  let gone = false;
  let drawn = "";

  async function download(kind) {
    const answer = await fetch(spoke(`${ROOT}/extension`), { method: "POST" }).catch(() => null);
    if (!answer?.ok) {
      const told = await answer?.json().catch(() => null);
      return toast(told?.error || t("The extension could not be downloaded; try again"), true);
    }
    saved(await answer.blob());
    guiding = kind;
    now = (await ask("GET", ROOT)) || now;
  }

  async function run(action) {
    if (busy) return;
    busy = true;
    paint();
    if (action === "install" || action === "update") await download(action);
    else now = (await ask("POST", `${ROOT}/${action}`)) || now;
    busy = false;
    if (gone) return;
    paint();
    wait();
  }

  function button(action) {
    const label = { install: t("Install"), update: t("Update"), disconnect: t("Disconnect"), reconnect: t("Reconnect") }[action];
    return h(`button.btn${action === "disconnect" ? ".ghost" : ""}`, { type: "button", disabled: busy || null, onclick: () => run(action) }, label);
  }

  function paint() {
    if (!now) return;
    const shape = JSON.stringify([now, guiding, busy]);
    if (shape === drawn) return;
    drawn = shape;
    const { off, rows, actions } = chromeRows(now, guiding);
    const steps = chromeGuide(guiding, now);
    const lines = rows.map((row, index) =>
      h(
        `li.set-item${row.on ? "" : ".off"}`,
        {},
        h(
          "div.set-line",
          {},
          h("span.set-tile", {}, icon("globe")),
          h("span.set-two", {}, h("span.set-name", {}, row.name, row.outdated ? h("span.set-badge", {}, t("Update available")) : null)),
          stateOf(row.on, guiding && !row.on ? t("Waiting for the extension") : ""),
          index === 0 ? actions.map(button) : null,
        ),
        index === 0 && steps.length ? h("ol.cn-steps", {}, steps.map((each, at) => step(each, at, toast))) : null,
      ),
    );
    replace(
      body,
      h("section.set-section", { "aria-label": t("Browser") }, sectionHead(t("Browser")), off ? h("p.set-quiet", {}, t("Using your own browser is off on this server. Ask an administrator.")) : h("ul.set-list", { "aria-live": "polite" }, lines)),
    );
  }

  function wait() {
    clearTimeout(timer);
    if (!gone) timer = setTimeout(look, guiding ? SOON : LATER);
  }

  async function look() {
    if (!busy && !document.hidden) {
      const told = await fetch(spoke(ROOT)).then((answer) => (answer.ok ? answer.json() : null)).catch(() => null);
      if (gone) return;
      if (told && !busy) {
        now = told;
        guiding = guidingNow(guiding, now);
        paint();
      }
    }
    wait();
  }

  look();
  return {
    destroy: () => {
      gone = true;
      clearTimeout(timer);
    },
  };
}
