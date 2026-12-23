import { h, ago, replace, toast } from "./dom.js";
import { focusDock } from "./composer.js";
import { planKey } from "./dock.js";
import { drawingKey } from "./drawing.js";
import { newTask, open, render, state } from "./app.js";
import { glyph } from "./glyphs.js";
import { detailOf, kindGlyph, metaOf, retry, reviewOf } from "./inboxitem.js";
import { arrive, glide, placesOf } from "./inboxmotion.js";
import { createVisit, progressLine } from "./inboxvisit.js";
import { judge } from "./planbar.js";
import { inboxNow, markRead, snooze } from "./marks.js";
import { steersItself, typing } from "./rail.js";
import { restore, sash } from "./sash.js";
import { moved, snoozeUntil } from "./waiting.js";
import { t } from "./words.js";

const visit = createVisit();

function row(item, on, pick) {
  return h(
    `button.in-row${on ? ".on" : ""}${item.done ? ".done" : ""}`,
    { type: "button", "aria-current": on ? "true" : null, "data-key": item.key, "data-slot": `${item.done ? "done" : "open"}|${item.key}`, "data-id": item.card.id, "data-side": "right", "data-look": item.kind === "review" && !item.done ? "review" : null, onclick: () => pick(item.key) },
    kindGlyph(item),
    h("span.in-title", {}, item.card.title),
    h("span.in-time", {}, ago(item.at)),
    h("span.in-meta", {}, metaOf(item)),
    h("span.in-dot", {}, item.unread ? h("i.in-unread", { "aria-label": t("Unread") }) : null),
  );
}

function clear() {
  return h(
    "div.in-clear",
    {},
    h("span.in-pile", { "aria-hidden": "true" }, h("i"), h("i"), h("i", {}, h("b", {}, glyph("check")), h("u"))),
    h("h3", {}, t("All clear")),
    state.may.drive ? h("button.btn.primary", { type: "button", onclick: () => newTask() }, t("New task"), h("kbd", {}, "C")) : null,
  );
}

export function mountInbox(root) {
  restore("inbox-w");
  const progress = progressLine();
  const rows = h("div.in-all");
  const list = h("section.in-list", { "aria-label": t("Inbox") }, progress.element, rows);
  const detail = h("section.in-detail", { "aria-live": "polite" });
  const border = sash({ name: "inbox-w", label: t("Resize the inbox"), measure: () => list.getBoundingClientRect().width, bounds: () => ({ min: 300, max: Math.min(640, window.innerWidth * 0.5) }) });
  const foot = h("div.in-column", {}, detail);
  root.append(h("div.inbox", {}, list, border, foot));
  const held = new Map();
  let picked = "";
  let shown = { open: [], done: [] };
  let painted = "";
  let laid = false;
  let met = false;
  let decided = false;

  const all = () => [...shown.open, ...shown.done];
  const current = () => all().find((item) => item.key === picked);

  function pick(key) {
    picked = key;
    const item = current();
    if (item?.unread) markRead([key]);
    paint(true);
    list.querySelector(`[data-key="${CSS.escape(key)}"]`)?.scrollIntoView({ block: "nearest" });
  }

  const placed = (item) => shown.open.findIndex((each) => each.key === item.key);

  function leave(item, at) {
    if (picked !== item.key) return;
    const rest = shown.open.filter((each) => each.key !== item.key);
    picked = (rest[at] || rest[at - 1] || rest[rest.length - 1])?.key || item.key;
    decided = picked !== item.key;
  }

  async function wake(item) {
    if (!(await snooze(item.key, null))) return;
    picked = item.key;
    update();
  }

  async function snoozed(item) {
    const at = placed(item);
    if (!(await snooze(item.key, snoozeUntil(Date.now())))) return;
    toast(t("Snoozed until tomorrow morning"), { action: { label: t("Undo"), run: () => wake(item) } });
    leave(item, at);
    update(true);
  }

  function heldOf(item) {
    if (held.has(item.key)) return held.get(item.key);
    const kept = {
      sending: false,
      repaint: () => paint(true),
      settle: async (work) => {
        if (kept.sending) return;
        kept.sending = true;
        const at = placed(item);
        paint(true);
        const done = await work();
        kept.sending = false;
        if (done?.id === item.card.id) Object.assign(item.card, done);
        if (done) leave(item, at);
        update(true);
        return done;
      },
      snooze: () => snoozed(item),
    };
    held.set(item.key, kept);
    return kept;
  }

  function aim(item) {
    const task = item?.card.id || "";
    if ((state.view.task || "") === task) return;
    state.view = { ...state.view, task };
    render();
  }

  function paint(force) {
    const item = current();
    aim(item);
    const before = placesOf(list);
    const held = document.activeElement?.closest?.(".in-rows > .in-row")?.dataset.slot;
    replace(
      rows,
      shown.open.length ? h("div.in-rows", {}, shown.open.map((each) => row(each, each.key === picked, pick))) : clear(),
      shown.done.length ? [h("h2.in-label", {}, t("Done|column")), h("div.in-rows", {}, shown.done.map((each) => row(each, each.key === picked, pick)))] : null,
    );
    if (held) list.querySelector(`[data-slot="${CSS.escape(held)}"]`)?.focus({ preventScroll: true });
    if (laid) glide(list, before);
    laid = shown.ready !== false;
    const mark = item ? `${item.key}|${item.done || ""}|${item.card.updatedAt}` : "";
    if (!force && mark === painted) return;
    const same = mark.split("|")[0] === painted.split("|")[0];
    painted = mark;
    if (detail.contains(document.activeElement) && !force && same) return;
    replace(detail, item ? detailOf(item, heldOf(item)) : []);
    detail.setAttribute("aria-label", item?.card.title || t("Inbox"));
    if (decided) arrive(detail);
    decided = false;
  }

  function follow() {
    if (!shown.ready) return;
    const keys = shown.open.map((item) => item.key);
    if (!met) visit.opened(keys);
    met = true;
    progress.update(visit.seen(keys));
  }

  function update(force = false) {
    shown = inboxNow();
    follow();
    if (!current()) picked = all()[0]?.key || "";
    const item = current();
    if (item?.unread) markRead([item.key]);
    paint(force);
  }

  function ready(item) {
    const kept = held.get(item.key)?.question;
    return Boolean(kept && (kept.picked.some((chosen) => chosen?.size) || kept.others.some((text) => String(text || "").trim())));
  }

  function lettered(item, key) {
    if (item.done || held.get(item.key)?.sending) return false;
    const kept = heldOf(item);
    if (item.kind === "permission") {
      const button = key.length === 1 ? detail.querySelector(`.in-actions [data-letter="${key}"]`) : null;
      button?.click();
      return Boolean(button);
    }
    if (item.kind === "plan") {
      const wanted = planKey(key, state.may);
      if (wanted === "accept") judge(item.card.id, "accept");
      if (wanted === "keep") focusDock();
      return Boolean(wanted);
    }
    if (item.kind === "question" && item.ask.drawing) return drawingKey(item.card, key, (kept.again ||= new Set()), kept.settle);
    if (item.kind === "failed" && key === "r" && state.may.drive) return kept.settle(() => retry(item)), true;
    return false;
  }

  function onKey(event) {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target) || steersItself(event.key, event.target)) return;
    if (event.target?.closest?.(".sel")) return;
    const item = current();
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (key === "j" || key === "k") {
      const next = moved(all(), picked, key === "j" ? 1 : -1);
      if (next) pick(next);
      return event.preventDefault();
    }
    if (!item) return;
    if (key === "Enter") {
      if (event.target?.closest?.("button, a, input, textarea") && !event.target.closest(".in-rows > .in-row")) return;
      if (item.kind === "question" && !item.done && ready(item)) return;
      event.preventDefault();
      return open(item.kind === "review" && !item.done ? reviewOf(item) : { name: "card", id: item.card.id });
    }
    if (lettered(item, key)) event.preventDefault();
  }

  document.addEventListener("keydown", onKey);
  update();
  return {
    foot,
    update,
    destroy: () => document.removeEventListener("keydown", onKey),
  };
}
