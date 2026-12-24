import { figure } from "./figures.js";
import { brandName } from "./logos.js";
import { byMaker, makerMark, makerName, modelTitle } from "./makers.js";
import { fullest } from "./providers.js";
import { NONE } from "./spendingquery.js";
import { money, t } from "./words.js";

export const HUES = 3;
export const REST = "rest";
const NAMED = { claude: "Claude Code" };

export function accountName(id) {
  if (id === NONE) return t("Account not recorded");
  return Object.hasOwn(NAMED, id) ? NAMED[id] : brandName(id);
}

export function squadName(name) {
  return !name || /\bsquad\b/i.test(name) ? name : t("Squad {}", name);
}

export function costOf(sum) {
  if (typeof sum.cost === "number") return money(sum.cost);
  if (typeof sum.credits === "number") return t("{} credits", figure(sum.credits));
  return "";
}

export const tokensOf = (sum) => t("{} tokens", figure(sum.tokens));

export const shownCost = (sum) => costOf(sum) || tokensOf(sum);

export function perTask(told) {
  return told.priced && typeof told.tasked.cost === "number" ? money(told.tasked.cost / told.priced) : "–";
}

export function chartOf(told) {
  const priced = told.bars.some((bar) => Object.values(bar).some(([cost]) => cost !== null));
  const at = priced ? 0 : 1;
  const used = (id) => told.bars.some((bar) => bar[id]?.[at] > 0);
  const main = told.series.slice(0, HUES).filter(used);
  const others = told.series.slice(HUES).filter(used);
  const hue = (id) => told.series.indexOf(id);
  const sum = (bar, ids) => ids.reduce((total, id) => total + (bar[id]?.[at] || 0), 0);
  const parts = [...main.map((id) => ({ id, look: `hue-${hue(id)}`, ids: [id] })), ...(others.length ? [{ id: others.length > 1 ? REST : others[0], look: "hue-rest", ids: others }] : [])];
  return { priced, parts, bars: told.bars.map((bar) => parts.map((part) => sum(bar, part.ids))) };
}

const STEPS = [1, 2, 2.5, 5, 10];

export function topOf(most) {
  if (!(most > 0)) return 1;
  const size = 10 ** Math.floor(Math.log10(most));
  return STEPS.find((step) => step * size >= most) * size;
}

export function windowOf(id, { own, server }) {
  const plans = [...(own || []), ...(server || [])].filter((each) => each.id === id && each.connected);
  return fullest(plans.flatMap((each) => each.windows || []));
}

export function modelMenu(rows, on, pick) {
  return byMaker(rows).map(({ maker, rows: mine }) => ({
    label: makerName(maker),
    icon: makerMark(maker),
    items: mine.map((row) => ({ label: row.id === NONE ? t("Model not recorded") : modelTitle(row, rows), match: `${makerName(maker)} ${row.name}`, side: shownCost(row), on: row.id === on, run: () => pick(row.id) })),
  }));
}
