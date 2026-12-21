import { h, replace, ago } from "./dom.js";
import { api, attempt, open, projectName, state, toast } from "./app.js";
import { columnsOf, droppable, pictures, pullTitle, said, shownPerson, viewOf } from "./cardview.js";
import { cardProps, watchCardKeys } from "./cardprops.js";
import { cardSvg, working } from "./cardglyph.js";
import { ofSquad } from "./squad.js";
import { stageMark } from "./stages.js";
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

function tile(card, update) {
  const view = viewOf(card, viewer());
  const age = ago(card.updatedAt);
  const attached = pictures(card);
  const hint = said(card);
  const named = [card.key, card.title].filter(Boolean).join(" ");
  const shown = shownPerson(card);
  const who = shown.person ? `, ${shown.assigned ? shown.person.name : t("Task of {}", shown.person.name)}` : "";
  const element = h(
    `article.card.${view.kind}`,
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
      "aria-label": `${named}, ${view.lead}, ${age}${who}`,
      title: [named, projectName(card), hint].filter(Boolean).join(" · "),
      onclick: () => open({ name: "card", id: card.id }),
    }),
    h("span.card-title", {}, card.title),
    h(
      "span.card-meta",
      {},
      view.unread ? h("i.card-new") : null,
      h("span.lead", {}, view.lead),
      view.dated ? h("span.when", {}, h("i.sep"), h("span.time", {}, age)) : null,
      attached ? h("span.card-clip", { title: many("{} picture attached", "{} pictures attached", attached) }, cardSvg("clip", 14), attached) : null,
    ),
    glyphOf(card, view),
    cardProps(card, update),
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
  const board = h(
    "section.board",
    { "aria-label": t("Board") },
    columns,
  );
  root.append(board);
  const unwatch = watchCardKeys(columns);

  function column({ spec, count, cards }) {
    const body = h("div.column-body", {}, cards.length ? cards.map((card) => tile(card, update)) : spec.empty && h("div.column-empty", {}, spec.empty()));
    const element = h(
      "section.column",
      {
        "aria-label": `${spec.name()}, ${count}`,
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
      h(
        "h2.column-head",
        {},
        stageMark(spec.stage),
        h("span.cname", {}, spec.name()),
      ),
      body,
    );
    return element;
  }

  function moveTo(id, column) {
    const card = state.cards.find((each) => each.id === id);
    if (!droppable(card, column, state.may)) return null;
    card.column = column;
    update();
    return attempt(() => api("POST", `/api/cards/${id}/move`, { column }));
  }

  async function dropped(id, spec) {
    const from = state.cards.find((each) => each.id === id)?.column;
    if (!(await moveTo(id, spec.id))) return;
    toast(t("Moved to {}", spec.name()), { action: { label: t("Undo"), run: () => moveTo(id, from) } });
  }

  function update() {
    const scroll = [...columns.querySelectorAll(".column-body")].map((body) => body.scrollTop);
    const before = new Map([...columns.querySelectorAll(".card[data-id]")].map((element) => [element.dataset.id, element.getBoundingClientRect()]));
    const first = !columns.childElementCount;
    const held = document.activeElement?.closest?.(".columns .card");
    const part = held && [...document.activeElement.classList].filter((name) => name.startsWith("card-")).pop();
    replace(columns, columnsOf(ofSquad(state.cards, state), viewer()).map(column));
    if (held) columns.querySelector(`.card[data-id="${CSS.escape(held.dataset.id)}"] .${part || "card-open"}`)?.focus({ preventScroll: true });
    columns.querySelectorAll(".column-body").forEach((body, index) => (body.scrollTop = scroll[index] || 0));
    if (!first) glide(before);
  }

  return { update, destroy: unwatch };
}
