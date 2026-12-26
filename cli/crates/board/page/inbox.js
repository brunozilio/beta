import { h, ago, icon, replace, toast } from "./dom.js";
import { focusDock } from "./composer.js";
import { planKey } from "./dock.js";
import { drawingKey, outdated } from "./drawing.js";
import { newTask, open, render, state } from "./app.js";
import { untilOf } from "./figures.js";
import { glyph } from "./glyphs.js";
import { clock, detailOf, kindGlyph, metaOf, retry, reviewOf } from "./inboxitem.js";
import { arrive, glide, placesOf } from "./inboxmotion.js";
import { createVisit, progressLine } from "./inboxvisit.js";
import { judge } from "./planbar.js";
import { inboxNow, markRead, snooze } from "./marks.js";
import { onPhone, steersItself, typing } from "./rail.js";
import { keepFocus } from "./reviewstep.js";
import { restore, sash } from "./sash.js";
import { moved, nextOf } from "./waiting.js";
import { many, t } from "./words.js";
import { adopted } from "./tasksync.js";

const CALM = 1000;
const visit = createVisit();

function row(item, on, pick) {
  return h(
    `button.in-row${on ? ".on" : ""}`,
    { type: "button", "aria-current": on ? "true" : null, "data-key": item.key, "data-slot": `open|${item.key}`, "data-id": item.card.id, "data-side": "right", "data-look": item.kind === "review" ? "review" : null, onclick: () => pick(item.key) },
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
    state.may.drive ? h("button.btn.primary", { type: "button", "data-slot": "new", onclick: () => newTask() }, t("New task"), h("kbd", {}, "C")) : null,
  );
}

function nap(item, wake) {
  const label = t("Bring back");
  return h(
    "div.in-nap",
    {},
    h("div", {}, h("strong", {}, item.card.title), h("small", {}, t("Snoozed until {}", untilOf(item.until)))),
    h("button.btn.in-wake", { type: "button", "aria-label": `${label}: ${item.card.title}`, "data-slot": `wake|${item.key}`, onclick: () => wake(item) }, label),
  );
}

function naps(items, unfolded, { turn, wake }) {
  if (!items.length) return null;
  return [
    h("button.in-naps", { type: "button", "aria-expanded": String(unfolded), "data-slot": "naps", onclick: turn }, clock(), many("{} snoozed|one", "{} snoozed", items.length), glyph("chevron", 12)),
    unfolded ? items.map((item) => nap(item, wake)) : null,
  ];
}

function watchField(foot, changed) {
  let down = false;
  let inside = false;
  let late = false;
  let erased = false;
  const inDock = (target) => Boolean(foot.querySelector(".dock-wrap")?.contains(target));
  const written = () => Boolean(foot.querySelector(".dock-text")?.value.trim() || foot.querySelector(".dock-thumb"));
  const answering = (target) => typing(target) && foot.contains(target) && Boolean(String(target.value || "").trim());
  const waits = () => down && (late = true);
  const check = () => waits() || changed();
  const press = (event) => {
    down = event.button === 0;
    inside = inDock(event.target);
  };
  const release = () =>
    setTimeout(() => {
      down = false;
      if (late) changed();
      late = false;
    }, 0);
  const ends = ["pointerup", "pointercancel", "blur"];
  foot.addEventListener("input", () => (erased = !written()));
  for (const name of ["focusout", "keyup", "click"]) foot.addEventListener(name, check);
  document.addEventListener("pointerdown", press, true);
  for (const name of ends) window.addEventListener(name, release);
  return {
    waits,
    busy: (already) => {
      const target = document.activeElement;
      return (down && inside) || inDock(target) ? written() || (already && erased) : answering(target);
    },
    destroy: () => {
      document.removeEventListener("pointerdown", press, true);
      for (const name of ends) window.removeEventListener(name, release);
    },
  };
}

export function mountInbox(root) {
  restore("inbox-w");
  const progress = progressLine();
  const rows = h("div.in-all");
  const list = h("section.in-list", { "aria-label": t("Inbox") }, progress.element, rows);
  const detail = h("section.in-detail", { "aria-live": "polite" });
  const border = sash({ name: "inbox-w", label: t("Resize the inbox"), measure: () => list.getBoundingClientRect().width, bounds: () => ({ min: 300, max: Math.min(640, window.innerWidth * 0.5) }) });
  const back = h("button.in-back", { type: "button", onclick: () => history.back() }, icon("left"), t("Inbox"));
  const foot = h("div.in-column", {}, back, detail);
  const box = h("div.inbox", {}, list, border, foot);
  let reading = false;
  root.append(box);
  const held = new Map();
  let picked = "";
  let shown = { open: [], snoozed: [] };
  let order = [];
  let frozen = null;
  let unfolded = false;
  let painted = "";
  let laid = false;
  let met = false;
  let decided = false;
  let calm = 0;
  const field = watchField(foot, () => frozen && render());

  const current = () => shown.open.find((item) => item.key === picked) || frozen;
  const reveal = (key) => list.querySelector(`[data-key="${CSS.escape(key)}"]`)?.scrollIntoView({ block: "nearest" });

  const unseen = () => onPhone() && !reading;

  function read(on) {
    if (on === reading) return;
    reading = on;
    box.classList.toggle("reading", on);
    if (on) detail.scrollTop = 0;
  }

  function enter(key) {
    if (unseen()) {
      history.pushState({ within: true }, "");
      read(true);
    }
    pick(key);
    if (onPhone()) back.focus({ preventScroll: true });
  }

  function pick(key) {
    picked = key;
    frozen = null;
    const item = current();
    if (item?.unread) markRead([key]);
    paint(true);
    reveal(key);
  }

  function leave(item) {
    if (picked !== item.key) return;
    const rest = shown.open.filter((each) => each.key !== item.key);
    picked = nextOf(order, rest, item.key) || item.key;
    decided = picked !== item.key;
    if (onPhone() && reading) history.back();
  }

  async function wake(item) {
    if (!(await snooze(item.key, null))) return;
    picked = item.key;
    update();
    reveal(item.key);
  }

  async function snoozed(item, until) {
    if (!(await snooze(item.key, until))) return;
    toast(t("Snoozed until {}", untilOf(until)), { action: { label: t("Undo"), run: () => wake(item) } });
    leave(item);
    update(true);
  }

  function turn() {
    unfolded = !unfolded;
    paint();
  }

  function heldOf(item) {
    if (held.has(item.key)) return held.get(item.key);
    const kept = {
      sending: false,
      repaint: () => paint(true),
      settle: async (work, act = "") => {
        if (kept.sending) return;
        kept.sending = true;
        paint(true);
        if (act) detail.querySelector(`[data-act="${act}"]`)?.setAttribute("aria-busy", "true");
        const done = await work();
        kept.sending = false;
        adopted(item.card, done);
        if (done) leave(item);
        update(true);
        return done;
      },
      snooze: (until) => snoozed(item, until),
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

  function refocus(slot) {
    const slots = [...list.querySelectorAll("[data-slot]")];
    const at = (name) => slots.find((each) => each.getAttribute("data-slot") === name);
    (at(slot) || at(slot.replace(/^wake\|/, "open|")))?.focus({ preventScroll: true });
  }

  function paint(force) {
    const item = current();
    aim(item);
    const before = placesOf(list);
    const held = document.activeElement?.closest?.("[data-slot]")?.getAttribute("data-slot");
    replace(rows, shown.open.length ? h("div.in-rows", {}, shown.open.map((each) => row(each, each.key === picked, enter))) : clear(), naps(shown.snoozed, unfolded, { turn, wake }));
    if (held) refocus(held);
    if (laid) glide(list, before);
    laid = shown.ready !== false;
    detail.inert = Boolean(frozen) && !detail.contains(document.activeElement);
    if (frozen) return;
    const mark = item ? `${item.key}|${item.card.updatedAt}` : "";
    if (!force && mark === painted) return;
    const same = mark.split("|")[0] === painted.split("|")[0];
    painted = mark;
    const stale = Boolean(item?.ask?.drawing) && outdated(detail, item.card, (heldOf(item).again ||= new Set()));
    if (detail.contains(document.activeElement) && !force && same && !stale) return;
    const draw = () => replace(detail, item ? detailOf(item, heldOf(item)) : []);
    stale ? keepFocus(detail, draw) : draw();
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
    if (frozen && !force && field.waits()) return;
    const was = current();
    shown = inboxNow();
    follow();
    if (!shown.snoozed.length) unfolded = false;
    const gone = was?.key === picked && !shown.open.some((each) => each.key === picked);
    frozen = gone && field.busy(Boolean(frozen)) ? was : null;
    if (!frozen) {
      const next = nextOf(order, shown.open, picked);
      if (picked && next !== picked) {
        decided = Boolean(next);
        calm = Date.now() + CALM;
      }
      picked = next;
      order = shown.open;
    }
    const item = current();
    if (item?.unread && !unseen()) markRead([item.key]);
    if (!item && reading) history.back();
    paint(force);
  }

  function ready(item) {
    const kept = held.get(item.key)?.question;
    return Boolean(kept && (kept.picked.some((chosen) => chosen?.size) || kept.others.some((text) => String(text || "").trim())));
  }

  function lettered(item, key) {
    if (Date.now() < calm || held.get(item.key)?.sending) return false;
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
      const next = moved(shown.open, picked, key === "j" ? 1 : -1);
      if (next) pick(next);
      return event.preventDefault();
    }
    if (!item || frozen) return;
    if (key === "Enter") {
      if (event.target?.closest?.("button, a, input, textarea") && !event.target.closest(".in-rows > .in-row")) return;
      if (item.kind === "tool" || (item.kind === "question" && ready(item))) return;
      event.preventDefault();
      return open(item.kind === "review" ? reviewOf(item) : { name: "card", id: item.card.id });
    }
    if (lettered(item, key)) event.preventDefault();
  }

  document.addEventListener("keydown", onKey);
  update();
  return {
    get foot() {
      const item = current();
      return item && item.kind !== "tool" ? foot : null;
    },
    update,
    destroy: () => {
      document.removeEventListener("keydown", onKey);
      field.destroy();
    },
  };
}
