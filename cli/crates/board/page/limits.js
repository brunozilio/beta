import { api, state } from "./app.js";
import { h, icon, replace } from "./dom.js";
import { meter } from "./setkit.js";
import { money, t } from "./words.js";

export const NEAR = 80;
const FRESH = 60_000;

export function spentPath(id, now = new Date()) {
  return `/api/projects/${id}/spent?since=${new Date(now.getFullYear(), now.getMonth(), 1).getTime()}`;
}

export function shareUsed({ limit, spent } = {}) {
  return limit > 0 ? Math.floor(((Number(spent) || 0) / limit) * 100) : 0;
}

export function amountSaid({ limit, spent }) {
  const used = money(Number(spent) || 0);
  return limit > 0 ? t("{} of {} this month", used, money(limit)) : t("{} this month", used);
}

export function warned(told, name) {
  const share = shareUsed(told);
  if (share < NEAR) return "";
  return share >= 100 ? t("{} reached the month's limit", name) : t("{} used {}% of the month's limit", name, share);
}

export function usedView(told, nameOf) {
  if (!told) return null;
  const share = shareUsed(told);
  const who = (told.who || []).filter((each) => each.spent > 0);
  return [
    told.limit > 0 ? meter(share, "i.set-meter", share >= NEAR) : null,
    h("p.sq-used", {}, amountSaid(told)),
    who.length ? h("ul.sq-who", { "aria-label": t("Who used it") }, who.map((each) => h("li", {}, h("span", {}, nameOf(each)), h("span", {}, money(each.spent))))) : null,
  ];
}

export function createLimitNotice({ clock = Date.now } = {}) {
  const element = h("p.dock-limit", { role: "status", hidden: true });
  let key = "";
  let at = 0;
  let told = null;
  let said = "";

  function paint(name) {
    const now = told ? warned(told, name) : "";
    const whole = now && `${now} ${amountSaid(told)}`;
    if (whole === said) return;
    said = whole;
    element.hidden = !now;
    replace(element, now ? [icon("warn"), h("span", {}, now), h("small", {}, amountSaid(told))] : []);
  }

  async function load(wanted, project) {
    at = clock();
    const found = await api("GET", spentPath(project.id)).catch(() => null);
    if (key !== wanted) return;
    told = found || told;
    paint(project.name);
  }

  function show(id) {
    const project = state.may.drive && state.projects.find((each) => each.id === id);
    const wanted = project?.limit > 0 ? `${project.id}:${project.limit}` : "";
    if (wanted !== key) {
      key = wanted;
      told = null;
      at = 0;
      paint("");
    }
    if (wanted && (!at || clock() - at > FRESH)) load(wanted, project);
  }

  return { element, show };
}
