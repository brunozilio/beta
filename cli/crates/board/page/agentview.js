import { agentRows } from "./agentitems.js";
import { agentKept, loadAgent } from "./agentstore.js";
import { createAnswering } from "./answering.js";
import { card as cardOf, render, state } from "./app.js";
import { h } from "./dom.js";
import { headOf } from "./terminal.js";
import { createStream } from "./stream.js";
import { timeline } from "./timeline.js";

const EVERY = 600;
const views = new Map();

const keptOf = (key) => views.get(key) || views.set(key, { expanded: new Set() }).get(key);

export function asksOf(card, thread) {
  return (card.items || []).filter((item) => item.kind === "ask" && item.from === thread).map((item) => ({ ...item, from: null }));
}

export function facedAs(card, thread, kept) {
  const { record, items } = kept;
  const running = record.state === "running";
  return { id: `${card.id}/${thread}`, title: record.label, column: "working", state: running ? "running" : record.state === "failed" ? "failed" : "idle", startedAt: record.at, planState: "none", jobs: card.jobs, items: [...asksOf(card, thread), ...items] };
}

export function agentView(id, part, { onBack, onEnd, lent }) {
  const thread = part.id;
  const view = keptOf(`${id}/${thread}`);
  const current = () => cardOf(id);
  const stream = createStream({ repaint: paint, editing: () => false });
  const answers = createAnswering({ id, view, current, root: () => ctx.root, update: paint, paint, from: thread });
  const name = agentRows(current(), thread).at(-1)?.label || thread;
  const head = headOf({ mark: "agent", name, onBack, onEnd });
  const element = h("section.apart-view", { "aria-label": name }, head.element, stream.scroller);
  let timer = 0;
  let live = false;
  let busy = false;
  let again = false;
  let stamp = "";

  const ctx = Object.assign(Object.create(lent), stream.lent, {
    apart: true,
    expanded: view.expanded,
    waiting: () => answers.waiting(current()),
    people: () => state.people,
    toggle: stream.toggles(view.expanded, () => paint(true)),
  });

  function paint(turning = false) {
    const kept = agentKept(id, thread);
    const card = current();
    if (!kept || !card || !element.isConnected || stream.waits()) return;
    const at = Number(kept.record.at) || 0;
    head.update({ at, ended: Number(kept.record.ended) || 0, running: kept.record.state === "running" });
    stream.draw(timeline(facedAs(card, thread, kept), ctx), { turning: turning === true });
  }

  async function next() {
    clearTimeout(timer);
    timer = 0;
    if (!live) return;
    if (busy) return void (again = true);
    if (!document.hidden) {
      busy = true;
      const before = agentKept(id, thread)?.record;
      const kept = await loadAgent(id, thread);
      busy = false;
      if (!live) return;
      paint();
      if (kept && (before?.state !== kept.record.state || before?.gone !== kept.record.gone)) render();
      if (again) return (again = false), next();
    }
    if (agentKept(id, thread)?.record.state === "running" || document.hidden) timer = setTimeout(next, EVERY);
  }

  function update(card) {
    const row = agentRows(card, thread).at(-1);
    const now = `${row?.status}:${row?.at}:${row?.ended}:${card.state}`;
    if (now !== stamp && live) next();
    stamp = now;
    paint();
  }

  return {
    element,
    update,
    start: () => {
      live = true;
      next();
    },
    stop: () => {
      live = false;
      clearTimeout(timer);
    },
    destroy: stream.stop,
    asks: () => answers.menuOf(current()),
    key: (key) => answers.pressed(key, current()),
    focus: () => stream.scroller.focus({ preventScroll: true }),
  };
}
