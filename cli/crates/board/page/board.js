import { h, icon, replace, ago } from "./dom.js";
import { api, attempt, open, projectName, state, toast } from "./app.js";
import { columnsOf, droppable, pictures, pullTitle, said, shownPerson, viewOf } from "./cardview.js";
import { cardProps, watchCardKeys } from "./cardprops.js";
import { cardSvg, working } from "./cardglyph.js";
import { fold, folded } from "./folds.js";
import { fullOf, lined } from "./lanes.js";
import { ofSquad } from "./squad.js";
import { stageMark } from "./stages.js";
import { noTasks } from "./starts.js";
import { lateOf, lateSaid, movedStays, stayed, usualOf } from "./stays.js";
import { moving } from "./stopping.js";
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

function summed({ spec, count, needs, usual }) {
  const full = fullOf(state.lanes, spec.id);
  const working = full ? `, ${t("Working now")}: ${full}` : "";
  const waiting = needs ? `, ${many("{} waits on you", "{} wait on you", needs)}` : "";
  const time = usual ? `, ${t("usually {}", stayed(usual))}` : "";
  return `${spec.name()}, ${count}${working}${waiting}${time}`;
}

function viewer() {
  return { me: state.me.id, may: state.may };
}

function tile(card, usual, update) {
  const view = viewOf(card, viewer());
  const over = lateOf(card, view, usual, Date.now());
  const late = over ? lateSaid(over) : "";
  const age = ago(card.updatedAt);
  const attached = pictures(card);
  const hint = view.why || said(card);
  const named = [card.key, card.title].filter(Boolean).join(" ");
  const shown = shownPerson(card);
  const who = shown.person ? `, ${shown.assigned ? shown.person.name : t("Task of {}", shown.person.name)}` : "";
  const element = h(
    `article.card.${view.kind}${view.needs ? ".needs" : ""}`,
    {
      draggable: state.may.drive ? "true" : "false",
      "data-id": card.id,
      ondragstart: (event) => {
        event.dataTransfer.setData("text/plain", card.id);
        event.dataTransfer.effectAllowed = "move";
        requestAnimationFrame(() => element.classList.add("dragging"));
      },
      ondragend: () => element.classList.remove("dragging"),
    },
    h("button.card-open", {
      "aria-label": `${named}, ${view.why || view.lead}, ${late || age}${who}`,
      "data-tip": [hint === view.lead ? "" : hint, late].filter(Boolean).join(" · ") || null,
      onclick: () => open({ name: "card", id: card.id }),
    }),
    h("span.card-title", {}, card.title),
    h(
      "span.card-meta",
      {},
      view.needs ? glyphOf(card, view) : null,
      h("span.lead", {}, view.lead),
      view.dated && !late ? h("span.when", {}, h("i.sep"), h("span.time", {}, age)) : null,
      attached ? h("span.card-clip", { "data-tip": many("{} picture attached", "{} pictures attached", attached) }, cardSvg("clip", 14), attached) : null,
    ),
    view.needs ? null : glyphOf(card, view),
    cardProps(card, update),
    late ? h("span.card-late", {}, late) : null,
  );
  return element;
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
  const unwatch = watchCardKeys(columns);

  function turn(name, shut) {
    fold(name, shut);
    update();
  }

  function head(given, foldable, shut) {
    const { spec, count, needs, usual } = given;
    const full = fullOf(state.lanes, spec.id);
    const inner = [
      stageMark(spec.stage),
      h("span.cname", {}, spec.name()),
      h("span.column-count", { "aria-hidden": "true", "data-tip": full ? t("Working now") : null }, full || String(count)),
      usual ? h("span.column-usual", { "aria-hidden": "true", "data-tip": t("Usual time, last 30 days") }, stayed(usual)) : null,
      needs ? h("span.column-needs", { "aria-hidden": "true", "data-tip": t("Waiting on you") }, cardSvg("wait", 14), String(needs)) : null,
    ];
    if (!foldable) return h("h2.column-head", {}, inner);
    const label = summed(given);
    return h("h2.column-head", {}, h("button.column-fold", { type: "button", "aria-label": label, "aria-expanded": String(!shut), onclick: () => turn(`column:${spec.id}`, !shut) }, inner, icon(shut ? "left" : "right")));
  }

  function column(given, times) {
    const { spec, cards } = given;
    const foldable = spec.id === "done";
    const shut = foldable && folded(`column:${spec.id}`);
    const tiles = (all) => all.map((card) => tile(card, times, update));
    const { free, line } = lined(cards);
    const body = shut ? null : h("div.column-body", {}, tiles(free), line.length ? h("p.column-line", {}, t("In the queue")) : null, tiles(line));
    const element = h(
      `section.column${shut ? ".shut" : ""}`,
      {
        "aria-label": summed(given),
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
      head(given, foldable, shut),
      body,
    );
    return element;
  }

  async function moveTo(id, column) {
    const card = state.cards.find((each) => each.id === id);
    if (!droppable(card, column, state.may)) return null;
    const wanted = moving(card, column);
    if (!wanted) return null;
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

  function update() {
    const scroll = [...columns.querySelectorAll(".column-body")].map((body) => body.scrollTop);
    const before = new Map([...columns.querySelectorAll(".card[data-id]")].map((element) => [element.dataset.id, element.getBoundingClientRect()]));
    const cards = ofSquad(state.cards, state);
    const empty = noTasks(state);
    const turned = document.activeElement?.matches?.(".columns .column-fold");
    const held = document.activeElement?.closest?.(".columns .card");
    const part = held && [...document.activeElement.classList].filter((name) => name.startsWith("card-")).pop();
    columns.hidden = empty;
    none.hidden = !empty || state.may.drive;
    const times = usualOf(cards, Date.now());
    replace(columns, empty ? null : columnsOf(cards, viewer()).map((each) => column({ ...each, usual: times.get(each.spec.id) }, times)));
    if (turned) columns.querySelector(".column-fold")?.focus({ preventScroll: true });
    if (held) (columns.querySelector(`.card[data-id="${CSS.escape(held.dataset.id)}"] .${part || "card-open"}`) || columns.querySelector(".shut .column-fold"))?.focus({ preventScroll: true });
    columns.querySelectorAll(".column-body").forEach((body, index) => (body.scrollTop = scroll[index] || 0));
    if (drawn) glide(before);
    drawn = true;
  }

  return { update, destroy: unwatch };
}
