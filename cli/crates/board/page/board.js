import { h, icon, replace, ago } from "./dom.js";
import { api, attempt, mayOn, open, projectName, state, toast } from "./app.js";
import { STAGES, columnsOf, droppable, pictures, pullTitle, resumable, said, viewOf } from "./cardview.js";
import { retry } from "./inboxitem.js";
import { openMenu } from "./menu.js";
import { askModel } from "./askmodel.js";
import { cardProps, watchCardKeys } from "./cardprops.js";
import { cardSvg, working } from "./cardglyph.js";
import { fold, folded } from "./folds.js";
import { frontable, lined, pausedIn, pausedSaid, whyWaits } from "./lanes.js";
import { ofSquad } from "./squad.js";
import { stageMark } from "./stages.js";
import { noTasks } from "./starts.js";
import { lateFor, lateOf, lateSaid, movedStays, usualOf } from "./stays.js";
import { moving, stops } from "./stopping.js";
import { taskActions } from "./taskmenu.js";
import { pauseButton, toFront } from "./waitline.js";
import { many, t } from "./words.js";

function glyphOf(card, view) {
  if (!view.glyph) return h("span.card-glyph");
  if (view.glyph === "work") return h("span.card-glyph.g-work", {}, working());
  if (card.pull && ["pull", "merged", "closed"].includes(view.glyph)) {
    const title = pullTitle(card.pull);
    return h(
      `a.card-glyph.card-pull.g-${view.glyph}.${view.tone}`,
      { href: card.pull.url, target: "_blank", rel: "noreferrer", "aria-label": title, "data-tip": title, "data-side": "top", draggable: "false" },
      cardSvg(view.glyph, 16),
    );
  }
  return h(`span.card-glyph.g-${view.glyph}`, {}, cardSvg(view.glyph, view.glyph === "stop" ? 14 : 16));
}

function viewer() {
  return { me: state.me.id, may: state.may };
}

function frontOf(card) {
  if (!frontable(card) || pausedIn(state.lanes, card.lane.name) || !mayOn(card).drive) return null;
  return h("button.card-prop.card-front", { type: "button", "aria-label": t("Move to front"), "data-tip": t("Move to front"), "data-side": "top", draggable: "false", onclick: () => toFront(card.id) }, icon("arrowUp"));
}

function resumeOf(card) {
  if (!resumable(card) || state.updating?.phase || !mayOn(card).drive) return null;
  const again = async () => (await retry({ card })) && toast(t("Resumed"));
  return h("button.card-prop.card-resume", { type: "button", "aria-label": t("Resume"), "data-tip": t("Resume"), "data-side": "top", draggable: "false", onclick: again }, icon("play"));
}

const movable = (card) => Boolean(mayOn(card).drive && !state.updating?.phase);

function factsOf(card, usual) {
  const view = viewOf(card, viewer());
  const spent = lateOf(card, view, usual, Date.now());
  const late = spent ? lateSaid(spent) : "";
  const draft = view.glyph === "draft";
  const hint = view.why || whyWaits(card, state.lanes) || said(card);
  return {
    view,
    draft,
    late,
    age: spent ? lateFor(spent) : ago(card.updatedAt),
    attached: pictures(card),
    hint: [hint === view.lead ? "" : hint, late].filter(Boolean).join(" · "),
    named: [card.key, card.title].filter(Boolean).join(" "),
    movable: movable(card),
    front: Boolean(frontOf(card)),
    resume: Boolean(resumeOf(card)),
    pull: card.pull ? [card.pull.url, pullTitle(card.pull)] : null,
    type: [card.taskType, card.taskTypeBy],
    priority: [card.priority, card.priorityBy, mayOn(card).drive],
    title: card.title,
  };
}

function tile(card, facts, update) {
  const { view, draft, late, age, attached } = facts;
  const lead = draft || view.quiet ? null : h("span.lead", {}, view.lead);
  const element = h(
    `article.card.${view.kind}${view.needs ? ".needs" : ""}`,
    {
      draggable: facts.movable ? "true" : "false",
      "data-id": card.id,
      ondragstart: (event) => {
        event.dataTransfer.setData("text/plain", card.id);
        event.dataTransfer.effectAllowed = "move";
        requestAnimationFrame(() => element.classList.add("dragging"));
      },
      ondragend: () => element.classList.remove("dragging"),
      oncontextmenu: (event) => (event.preventDefault(), actions(element, card.id)),
    },
    h("button.card-open", {
      "aria-label": `${facts.named}, ${view.why || view.lead}, ${late || age}`,
      "data-tip": facts.hint || null,
      onclick: () => open({ name: "card", id: card.id }),
    }),
    h("span.card-title", {}, card.title),
    h(
      "span.card-meta",
      {},
      view.needs ? h("span.card-turn", {}, glyphOf(card, view), lead) : lead,
      late || view.dated ? h(`span.when${late ? ".late" : ""}${view.quiet ? ".alone" : ""}`, {}, lead ? h("i.sep") : null, h("span.time", {}, age)) : null,
      attached ? h("span.card-clip", { "data-tip": many("{} picture attached", "{} pictures attached", attached) }, cardSvg("clip", 14), attached) : null,
    ),
    view.needs || draft ? null : frontOf(card) || resumeOf(card) || glyphOf(card, view),
    cardProps(card, update),
  );
  return element;
}

function actions(element, id) {
  const anchor = element.querySelector(".card-open");
  const groups = taskActions(id);
  if (groups.length) openMenu({ anchor, label: t("Task actions"), side: "bottom", groups });
}

const still = window.matchMedia("(prefers-reduced-motion: reduce)");

function token(name) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

function glide(before) {
  if (still.matches) return;
  const regular = parseFloat(token("--regular")) || 250;
  const easing = token("--ease-out") || "ease-out";
  for (const element of document.querySelectorAll(".columns .card[data-id]")) {
    const was = before.get(element.dataset.id);
    if (!was) {
      element.animate([{ opacity: 0, transform: "translateY(-8px)", filter: "blur(4px)" }, { opacity: 1, transform: "none", filter: "blur(0)" }], { duration: regular, easing });
      continue;
    }
    const now = element.getBoundingClientRect();
    const dx = was.left - now.left;
    const dy = was.top - now.top;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
    element.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: regular, easing });
  }
}

export function mountBoard(root) {
  const columns = h("div.columns");
  const none = h("h1.board-none", {}, t("No tasks yet"));
  const board = h("section.board", { "aria-label": t("Board") }, columns, none);
  let drawn = false;
  root.append(board);
  const unwatch = watchCardKeys(columns, (id, element) => actions(element, id));

  function turn(name, shut) {
    fold(name, shut);
    update();
  }

  function head(spec, foldable, shut) {
    const inner = [stageMark(spec.stage), h("span.cname", {}, spec.name())];
    if (!foldable) return h("h2.column-head", {}, inner);
    return h("h2.column-head", {}, h("button.column-fold", { type: "button", "aria-label": spec.name(), "aria-expanded": String(!shut), onclick: () => turn(`column:${spec.id}`, !shut) }, inner, icon(shut ? "left" : "right")));
  }

  function lineHead(id, line) {
    const lane = line[0]?.lane.name || id;
    const paused = pausedIn(state.lanes, lane);
    if (!line.length && paused !== "hand") return null;
    const stage = STAGES.find((each) => each.id === lane);
    const button = state.may.manage && paused !== "update" ? pauseButton("button.column-pause", stage, update) : null;
    if (button) button.dataset.lane = id;
    return h(`div.column-line${paused ? ".off" : ""}`, {}, h("span", {}, pausedSaid(state.lanes, lane)), button);
  }

  function column(given) {
    const { spec, cards } = given;
    const foldable = spec.id === "done";
    const shut = foldable && folded(`column:${spec.id}`);
    const { free, line } = lined(cards);
    const tiles = (all) => all.map((card) => given.tiles[cards.indexOf(card)]);
    const body = shut ? null : h("div.column-body", {}, tiles(free), lineHead(spec.id, line), tiles(line));
    const element = h(
      `section.column${shut ? ".shut" : ""}`,
      {
        "aria-label": spec.name(),
        ondragover: (event) => {
          event.preventDefault();
          element.classList.add("over");
        },
        ondragleave: (event) => {
          if (!element.contains(event.relatedTarget)) element.classList.remove("over");
        },
        ondrop: (event) => {
          event.preventDefault();
          element.classList.remove("over");
          dropped(event.dataTransfer.getData("text/plain"), spec);
        },
      },
      head(spec, foldable, shut),
      body,
    );
    return element;
  }

  async function moveTo(id, column, sure = false) {
    const card = state.cards.find((each) => each.id === id);
    if (state.updating?.phase || !droppable(card, column, mayOn(card))) return null;
    if (column === "planning" && card.column === "backlog" && !card.model) return askModel(id, () => moveTo(id, column)), null;
    if (!sure && stops(card, column)) return toast(t("The agent is still working"), { action: { label: t("Stop and move"), run: () => moveTo(id, column, true) } }), null;
    const wanted = moving(card, column);
    const { column: from, stays } = card;
    card.stays = movedStays(card, column, Date.now());
    card.column = column;
    update();
    const moved = await attempt(() => api("POST", `/api/cards/${id}/move`, wanted));
    const now = state.cards.find((each) => each.id === id);
    if (!moved && now?.column === column) {
      now.column = from;
      now.stays = stays;
      update();
    }
    return moved;
  }

  async function dropped(id, spec) {
    const from = state.cards.find((each) => each.id === id)?.column;
    if (!(await moveTo(id, spec.id))) return;
    toast(t("Moved to {}", spec.name()), { action: { label: t("Undo"), run: () => moveTo(id, from) } });
  }

  const made = new Map();
  let shown = [];

  function tiled(card, times, seen) {
    const facts = factsOf(card, times);
    const key = JSON.stringify(facts);
    const kept = made.get(card.id);
    const element = kept?.key === key ? kept.element : tile(card, facts, update);
    seen.set(card.id, { key, element });
    return element;
  }

  function refocus(held, part, lane, turned) {
    if (turned) columns.querySelector(".column-fold")?.focus({ preventScroll: true });
    if (lane) columns.querySelector(`.column-pause[data-lane="${lane}"]`)?.focus({ preventScroll: true });
    if (!held) return;
    const again = (name) => columns.querySelector(`.card[data-id="${CSS.escape(held)}"] .${name}`);
    (again(part || "card-open") || again("card-open") || columns.querySelector(".shut .column-fold"))?.focus({ preventScroll: true });
  }

  function update() {
    const cards = ofSquad(state.cards, state);
    const empty = noTasks(state);
    columns.hidden = empty;
    none.hidden = !empty || state.may.drive;
    const times = usualOf(cards, Date.now());
    const seen = new Map();
    const next = empty ? [] : columnsOf(cards, viewer()).map((each) => ({ ...each, tiles: each.cards.map((card) => tiled(card, times, seen)) }));
    made.clear();
    for (const [id, each] of seen) made.set(id, each);
    const lanes = JSON.stringify([state.lanes?.paused, state.lanes?.planning?.paused, state.lanes?.working?.paused, state.may.manage]);
    const same = (now, was) => was && was.lanes === lanes && was.shut === folded(`column:${now.spec.id}`) && was.tiles.length === now.tiles.length && now.tiles.every((tile, at) => tile === was.tiles[at]);
    const changed = next.length !== shown.length || next.some((each, at) => !same(each, shown[at]));
    if (!changed) return;
    const active = document.activeElement;
    const inside = columns.contains(active);
    const held = inside ? active.closest(".card")?.dataset.id : "";
    const part = held && [...active.classList].filter((name) => name.startsWith("card-")).pop();
    const lane = inside && active.matches(".column-pause") ? active.dataset.lane : "";
    const turned = inside && active.matches(".column-fold");
    const before = new Map([...columns.querySelectorAll(".card[data-id]")].map((element) => [element.dataset.id, element.getBoundingClientRect()]));
    shown = next.map((each, at) => {
      if (same(each, shown[at])) return shown[at];
      const scroll = shown[at]?.element.querySelector(".column-body")?.scrollTop || 0;
      return { ...each, lanes, shut: folded(`column:${each.spec.id}`), scroll, element: column(each) };
    });
    const kids = [...columns.children];
    if (kids.length !== shown.length) replace(columns, shown.map((each) => each.element));
    else shown.forEach((each, at) => kids[at] !== each.element && kids[at].replaceWith(each.element));
    for (const each of shown) {
      const body = each.element.querySelector(".column-body");
      if (each.scroll && body) body.scrollTop = each.scroll;
      each.scroll = 0;
    }
    if (inside && !columns.contains(document.activeElement)) refocus(held, part, lane, turned);
    if (drawn) glide(before);
    drawn = true;
  }

  return { update, destroy: unwatch };
}
