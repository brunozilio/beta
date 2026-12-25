import { api, attempt, card as cardOf, open, state } from "./app.js";
import { h, replace } from "./dom.js";
import { clear, focused, head, lists } from "./engineerview.js";
import { mergePulls, openPull } from "./mergeway.js";
import { repaint, waitingLines } from "./setkit.js";
import { t } from "./words.js";

const WAIT = 15_000;
const PLACE = "/api/server/engineer";

const signed = (cards) => JSON.stringify(cards.filter((card) => card.engineer).map((card) => [card.id, card.column, card.state, card.added, card.removed, card.pull]));

export function mountEngineer(root, _view, tools) {
  const body = h("div.eng-in", {}, waitingLines(5));
  root.append(h("section.eng", { "aria-label": t("Maintenance") }, body));
  const kept = { opened: "", whole: new Set() };
  let told = null;
  let problem = "";
  let at = 0;
  let busy = false;
  let gone = false;
  let seen = "";
  let timer = 0;

  async function doing(work) {
    if (busy) return;
    busy = true;
    paint();
    await work();
    busy = false;
    await load();
  }

  const change = (method, sent) => doing(() => attempt(() => api(method, PLACE, sent)));
  const acts = {
    open: (it) => open({ name: "card", id: it.card }),
    approve: (it) => doing(() => openPull(it.card)),
    merge: (it) => doing(() => mergePulls(it.card)),
    dismiss: (it) => change("POST", { key: it.key, act: "dismiss" }),
    start: (it) => change("POST", { key: it.key, act: "start" }),
    unfold: (it) => ((kept.opened = kept.opened === it.key ? "" : it.key), paint()),
    more: (id) => (kept.whole.add(id), paint()),
    step: (by) => ((at += by), paint()),
  };

  function paint() {
    if (gone) return;
    if (!told) {
      if (problem) replace(body, h("div.eng-broken", { role: "alert" }, h("p", {}, problem), h("button.btn", { type: "button", onclick: load }, t("Try again"))));
      return;
    }
    const yours = told.cases.filter((it) => it.phase === "yours");
    at = yours.length ? (at + yours.length) % yours.length : 0;
    const it = yours[at];
    repaint(body, () => replace(body, it ? focused({ it, card: cardOf(it.card), at, all: yours.length }, acts, busy) : clear(), lists(told.cases, kept, acts, busy)));
    replace(tools, head(told, () => change("PUT", { paused: !told.paused }), busy));
  }

  async function load() {
    clearTimeout(timer);
    if (gone) return;
    if (!document.hidden) {
      seen = signed(state.cards);
      const found = await api("GET", PLACE).then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
      if (found.value) told = found.value;
      problem = found.problem || "";
      paint();
    }
    if (!gone) timer = setTimeout(load, WAIT);
  }

  load();
  return {
    foot: null,
    update: () => told && !busy && signed(state.cards) !== seen && load(),
    destroy: () => {
      gone = true;
      clearTimeout(timer);
    },
  };
}
