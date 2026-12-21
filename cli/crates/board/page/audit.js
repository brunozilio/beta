import { h, icon, replace } from "./dom.js";
import { detailsOf, whenOf } from "./figures.js";
import { t } from "./words.js";

export function auditPath(words, before) {
  const query = new URLSearchParams({ q: words });
  if (before) query.set("before", before);
  return `/api/audit?${query}`;
}

export function paging(rows, next) {
  return { more: next !== null, none: rows === 0 && next === null };
}

export function refused(line) {
  return / (refused|failed)$/.test(line.did);
}

function auditRow(line) {
  return h(
    "tr",
    {},
    h("td.a-when", { title: line.at }, whenOf(line.at)),
    h("td.a-who", { title: line.via }, line.name),
    h(`td.a-did${refused(line) ? ".bad" : ""}`, {}, line.did),
    h("td.a-about", {}, detailsOf(line)),
  );
}

export function mountAudit(body, ask) {
  let next = null;
  let asking = 0;
  let typing = null;
  const rows = h("tbody");
  const more = h("button.btn.set-more", { hidden: true, onclick: () => load(next) }, t("Load more"));
  const none = h("div.set-empty", { hidden: true }, t("No matches"));
  const field = h("input", {
    type: "search",
    placeholder: t("Search"),
    "aria-label": t("Search the audit"),
    oninput: () => {
      clearTimeout(typing);
      typing = setTimeout(() => load(null), 250);
    },
  });

  async function load(before) {
    const ticket = ++asking;
    more.disabled = true;
    const found = await ask("GET", auditPath(field.value, before));
    more.disabled = false;
    if (!found || ticket !== asking) return;
    if (!before) rows.replaceChildren();
    rows.append(...found.lines.map(auditRow));
    next = found.next;
    const shown = paging(rows.childElementCount, next);
    more.hidden = !shown.more;
    none.hidden = !shown.none;
  }

  replace(
    body,
    h(
      "section.set-section",
      {},
      h("div.set-head", {}, h("h2", {}, t("Audit")), h("span.grow"), h("label.set-search", {}, icon("search"), field)),
      h("div.set-table", {}, h("table.audit", {}, h("thead", {}, h("tr", {}, [t("When"), t("Who"), t("Action"), t("Details")].map((name) => h("th", { scope: "col" }, name)))), rows), none),
      more,
    ),
  );
  load(null);
  return {
    keep: () => field.value,
    take: (words) => {
      field.value = words;
      load(null);
    },
  };
}
