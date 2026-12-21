import { card, open, state } from "./app.js";
import { auditDetail, auditPath, auditRow, CHOSEN, chipValue, narrowed, OUTCOMES, paging, PERIODS } from "./auditview.js";
import { h, icon, replace } from "./dom.js";
import { openMenu } from "./menu.js";
import { t } from "./words.js";

const SKELETON = 5;
const SEARCHED = 8;

function skeleton() {
  return Array.from({ length: SKELETON }, () => h("tr.au-skel", { "aria-hidden": "true" }, ["w1", "w2", "w3", "w4"].map((size) => h("td", {}, h(`span.au-bar.${size}`)))));
}

export function mountAudit(body, ask) {
  const filter = { words: "" };
  let facets = { people: [], actions: [], ways: [] };
  let next = null;
  let asking = 0;
  let typing = null;
  const rows = h("tbody", { onkeydown: steer });
  const more = h("button.btn.set-more", { type: "button", hidden: true, onclick: () => load(next) }, t("Load more"));
  const none = h("div.set-empty.au-empty", { hidden: true, role: "status" });
  const table = h("table.au-table", { "aria-label": t("Audit") }, h("thead", {}, h("tr", {}, [t("When"), t("Who"), t("Action"), t("Details")].map((name) => h("th", { scope: "col" }, name)))), rows);
  const chips = h("div.au-chips", { role: "group", "aria-label": t("Filters") });
  const field = h("input", {
    type: "search",
    placeholder: t("Search"),
    "aria-label": t("Search the audit"),
    oninput: () => {
      filter.words = field.value;
      clearTimeout(typing);
      typing = setTimeout(() => load(null), 250);
    },
  });

  function choose(key, value) {
    filter[key] = filter[key] === value ? undefined : value;
    paintChips();
    load(null);
  }

  function clear(key) {
    filter[key] = undefined;
    paintChips();
    load(null);
  }

  function itemsOf(key) {
    const listed = { who: facets.people, did: facets.actions, via: facets.ways, outcome: OUTCOMES() }[key] || [];
    return listed.map((each) => ({ label: each.name, side: key === "who" && each.name !== each.id ? each.id : null, on: filter[key] === each.id, run: () => choose(key, each.id) }));
  }

  function dates() {
    const now = filter.period?.id === "range" ? filter.period : {};
    const changed = () => {
      const range = { id: "range", from: from.value, to: to.value };
      filter.period = range.from || range.to ? range : undefined;
      paintChips();
      load(null);
    };
    const from = h("input.au-date", { type: "date", value: now.from || "", "aria-label": t("From"), onchange: changed });
    const to = h("input.au-date", { type: "date", value: now.to || "", "aria-label": t("To"), onchange: changed });
    return h("div.au-range", {}, h("label", {}, h("span", {}, t("From")), from), h("label", {}, h("span", {}, t("To")), to));
  }

  function menuOf(key, name, anchor) {
    if (key === "period") {
      const items = PERIODS().map((each) => ({ label: each.name, on: filter.period?.id === each.id, run: () => choose("period", filter.period?.id === each.id ? filter.period : { id: each.id }) }));
      return openMenu({ anchor, label: name, groups: [{ items }], head: dates(), width: 320 });
    }
    const items = itemsOf(key);
    openMenu({ anchor, label: name, groups: [{ items }], search: items.length > SEARCHED, placeholder: name, empty: t("No matches") });
  }

  function chip(key, name) {
    const value = chipValue(key, filter, facets);
    const pick = h(
      "button.au-pick",
      { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", onclick: (event) => menuOf(key, name, event.currentTarget) },
      h("span.au-name", {}, name),
      value ? h("span.au-value", {}, value) : icon("down"),
    );
    const drop = value ? h("button.au-drop", { type: "button", "aria-label": t("Clear"), "data-tip": t("Clear"), "data-side": "top", onclick: () => clear(key) }, icon("x")) : null;
    return h(`span.au-chip${value ? ".on" : ""}`, {}, pick, drop);
  }

  function paintChips() {
    const all = [
      ["who", t("Who")],
      ["did", t("Action")],
      ["via", t("Way in")],
      ["outcome", t("Outcome")],
      ["period", t("Period")],
    ].map(([key, name]) => chip(key, name));
    const any = CHOSEN.some((key) => filter[key]) || filter.period;
    const reset = () => {
      for (const key of [...CHOSEN, "period"]) filter[key] = undefined;
      paintChips();
      load(null);
    };
    replace(chips, ...all, any ? h("button.au-reset", { type: "button", onclick: reset }, t("Clear")) : null);
  }

  function toggle(row, entry) {
    const expanded = row.getAttribute("aria-expanded") === "true";
    row.setAttribute("aria-expanded", String(!expanded));
    if (expanded) return row.nextElementSibling?.classList.contains("au-more") && row.nextElementSibling.remove();
    const known = { open, manages: Boolean(state.may?.manage), task: (id) => Boolean(card(id)), squad: (id) => (state.projects || []).some((each) => each.id === id) };
    row.after(h("tr.au-more", {}, h("td", { colSpan: 4 }, auditDetail(entry, known))));
  }

  function focusRow(row) {
    if (!row) return;
    for (const each of rows.querySelectorAll(".au-row[tabindex='0']")) each.tabIndex = -1;
    row.tabIndex = 0;
    row.focus();
  }

  function steer(event) {
    const row = event.target.closest?.(".au-row");
    if (!row) return;
    const all = [...rows.querySelectorAll(".au-row")];
    const at = all.indexOf(row);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 }[event.key];
    if (to !== undefined) {
      event.preventDefault();
      return focusRow(all[Math.max(0, Math.min(all.length - 1, to))]);
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      row.click();
    }
  }

  function shown(entry) {
    const row = auditRow(entry, () => {
      focusRow(row);
      toggle(row, entry);
    });
    return row;
  }

  async function load(before) {
    const ticket = ++asking;
    more.disabled = true;
    if (!before) {
      table.setAttribute("aria-busy", "true");
      replace(rows, ...skeleton());
      none.hidden = true;
    }
    const found = await ask("GET", auditPath(filter, before));
    if (ticket !== asking) return;
    more.disabled = false;
    table.removeAttribute("aria-busy");
    if (!found) return replace(rows);
    if (!before) replace(rows);
    rows.append(...found.lines.map(shown));
    const first = rows.querySelector(".au-row");
    if (first && !rows.querySelector(".au-row[tabindex='0']")) first.tabIndex = 0;
    next = found.next;
    const showing = paging(rows.querySelectorAll(".au-row").length, next);
    more.hidden = !showing.more;
    none.hidden = !showing.none;
    none.textContent = narrowed(filter) ? t("No matches") : t("Nothing recorded yet");
  }

  async function learn() {
    const found = await ask("GET", "/api/audit?facets=1");
    if (found) facets = found;
    paintChips();
  }

  replace(
    body,
    h(
      "section.set-section.au",
      {},
      h("div.set-head", {}, h("h2", {}, t("Audit")), h("span.grow"), h("label.set-search", {}, icon("search"), field)),
      chips,
      h("div.set-table.au-frame", {}, table, none),
      more,
    ),
  );
  paintChips();
  learn();
  load(null);
  return {
    keep: () => field.value,
    take: (words) => {
      field.value = words;
      filter.words = words;
      load(null);
    },
  };
}
